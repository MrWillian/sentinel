//! Server-sent events from `GET /v1/stream` (WID-25, WID-35, WID-36, WID-47, WID-54).

use sentinel::config::{Config, Paths};
use sentinel::portcheck::Ownership;
use sentinel::protocol::StreamEvent;
use sentinel::token;
use std::io::{BufRead, BufReader, Read};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

/// How long a stream may stay silent, including a missing `: ping`, before it counts as a drop.
pub const SILENCE: Duration = Duration::from_secs(45);
/// Pause before the next attempt when the daemon is down, rejects the token, or the port is not ours.
pub const RETRY: Duration = Duration::from_secs(2);

// StreamEvent grows with the protocol fields; the variant is still one value per event.
#[allow(clippy::large_enum_variant)]
#[derive(Debug)]
pub enum Update {
    Event(StreamEvent),
    Down,
}

/// Incremental SSE parser. A line that arrives split across two `feed` calls
/// is held until the newline shows up. Comment lines (`: ping`) are ignored.
#[derive(Debug, Default)]
pub struct Parser {
    buf: String,
    event: String,
    data: Vec<String>,
    saw_data: bool,
}

impl Parser {
    pub fn new() -> Parser {
        Parser::default()
    }

    /// Returns every event completed by `chunk`, as `(event name, data)`.
    pub fn feed(&mut self, chunk: &str) -> Vec<(String, String)> {
        self.buf.push_str(chunk);
        let mut out = Vec::new();
        while let Some((line, rest)) = split_line(&self.buf) {
            self.buf = rest;
            self.take_line(&line, &mut out);
        }
        out
    }

    fn take_line(&mut self, line: &str, out: &mut Vec<(String, String)>) {
        if line.is_empty() {
            if self.saw_data {
                let name = if self.event.is_empty() {
                    "message".to_string()
                } else {
                    std::mem::take(&mut self.event)
                };
                out.push((name, self.data.join("\n")));
            } else {
                self.event.clear();
            }
            self.data.clear();
            self.saw_data = false;
            return;
        }
        if line.starts_with(':') {
            return;
        }
        let (field, value) = match line.split_once(':') {
            Some((field, value)) => (field, value.strip_prefix(' ').unwrap_or(value)),
            None => (line, ""),
        };
        match field {
            "event" => self.event = value.to_string(),
            "data" => {
                self.data.push(value.to_string());
                self.saw_data = true;
            }
            _ => {}
        }
    }
}

/// Splits on `\n`, `\r\n` or a bare `\r`. `None` while the line is still open.
fn split_line(buf: &str) -> Option<(String, String)> {
    let bytes = buf.as_bytes();
    let pos = bytes.iter().position(|b| *b == b'\n' || *b == b'\r')?;
    let (line, rest) = buf.split_at(pos);
    let rest = rest
        .strip_prefix("\r\n")
        .or_else(|| rest.strip_prefix('\n'))
        .or_else(|| rest.strip_prefix('\r'))
        .unwrap_or(rest);
    Some((line.to_string(), rest.to_string()))
}

/// Owns the background thread. Dropping it asks the reconnect loop to stop
/// and returns at once. The thread may still be inside `read_line` until the
/// read timeout (`SILENCE`, 45s) or the next send; joining it here would freeze
/// the GTK thread for that long.
pub struct Connection {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for Connection {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.thread.take();
    }
}

/// Reads the stream and retries. `check` decides whether the port may receive the token.
pub fn connect(
    paths: Paths,
    cfg: Config,
    tx: Sender<Update>,
    check: impl Fn(u16) -> Ownership + Send + 'static,
) -> Connection {
    connect_for(paths, cfg, tx, check, SILENCE, RETRY)
}

pub fn connect_for(
    paths: Paths,
    cfg: Config,
    tx: Sender<Update>,
    check: impl Fn(u16) -> Ownership + Send + 'static,
    silence: Duration,
    retry: Duration,
) -> Connection {
    let stop = Arc::new(AtomicBool::new(false));
    let running = Arc::clone(&stop);
    let thread = thread::spawn(move || loop {
        if running.load(Ordering::Relaxed) {
            return;
        }
        if check(cfg.port) != Ownership::Mine {
            if tx.send(Update::Down).is_err() {
                return;
            }
            pause(&running, retry);
            continue;
        }
        let Ok(bearer) = token::read(&paths) else {
            if tx.send(Update::Down).is_err() {
                return;
            }
            pause(&running, retry);
            continue;
        };
        if let Ok(reader) = open_stream(cfg.port, &bearer, silence) {
            pump(&running, &tx, reader);
        }
        if running.load(Ordering::Relaxed) || tx.send(Update::Down).is_err() {
            return;
        }
        pause(&running, retry);
    });
    Connection {
        stop,
        thread: Some(thread),
    }
}

fn open_stream(port: u16, token: &str, silence: Duration) -> Result<impl Read, String> {
    let url = format!("http://127.0.0.1:{port}/v1/stream");
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(2))
        .timeout_read(silence)
        .build()
        .get(&url)
        .set("Authorization", &format!("Bearer {token}"))
        .set("Accept", "text/event-stream")
        .call()
        .map(|response| response.into_reader())
        .map_err(|err| err.to_string())
}

fn pump(stop: &AtomicBool, tx: &Sender<Update>, reader: impl Read) {
    let mut parser = Parser::new();
    let mut lines = BufReader::new(reader);
    let mut line = String::new();
    loop {
        if stop.load(Ordering::Relaxed) {
            return;
        }
        line.clear();
        match lines.read_line(&mut line) {
            Ok(0) | Err(_) => return,
            Ok(_) => {
                for (name, data) in parser.feed(&line) {
                    let Some(event) = decode(&name, &data) else {
                        continue;
                    };
                    if tx.send(Update::Event(event)).is_err() {
                        return;
                    }
                }
            }
        }
    }
}

pub fn decode(event: &str, data: &str) -> Option<StreamEvent> {
    match event {
        "snapshot" => serde_json::from_str(data).ok().map(StreamEvent::Snapshot),
        "request" => serde_json::from_str(data).ok().map(StreamEvent::Request),
        "session" => {
            let value: serde_json::Value = serde_json::from_str(data).ok()?;
            if value.get("status").and_then(|s| s.as_str()) == Some("gone") {
                Some(StreamEvent::SessionGone {
                    id: value.get("id")?.as_str()?.to_string(),
                })
            } else {
                serde_json::from_str(data).ok().map(StreamEvent::Session)
            }
        }
        _ => None,
    }
}

fn pause(stop: &AtomicBool, total: Duration) {
    let step = Duration::from_millis(20);
    let start = std::time::Instant::now();
    while start.elapsed() < total {
        if stop.load(Ordering::Relaxed) {
            return;
        }
        thread::sleep(step.min(total.saturating_sub(start.elapsed())));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simple_event() {
        let mut parser = Parser::new();
        let events = parser.feed("event: snapshot\ndata: {\"sessions\":[]}\n\n");
        assert_eq!(
            events,
            vec![("snapshot".to_string(), "{\"sessions\":[]}".to_string())]
        );
    }

    #[test]
    fn multiline_data_is_joined() {
        let mut parser = Parser::new();
        let events = parser.feed("event: request\ndata: {\"a\":1}\ndata: {\"b\":2}\n\n");
        assert_eq!(
            events,
            vec![("request".to_string(), "{\"a\":1}\n{\"b\":2}".to_string())]
        );
    }

    #[test]
    fn ping_comment_is_ignored() {
        let mut parser = Parser::new();
        let events = parser.feed(": ping\n\nevent: session\ndata: {\"id\":\"s1\"}\n\n");
        assert_eq!(
            events,
            vec![("session".to_string(), "{\"id\":\"s1\"}".to_string())]
        );
    }

    #[test]
    fn line_split_across_two_feeds() {
        let mut parser = Parser::new();
        assert!(parser.feed("event: snap").is_empty());
        let events = parser.feed("shot\ndata: {}\n\n");
        assert_eq!(events, vec![("snapshot".to_string(), "{}".to_string())]);
    }

    use sentinel::config::{Config, Paths};
    use sentinel::portcheck::Ownership;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::{mpsc, Mutex};
    use std::time::Instant;

    fn temp_paths(tag: &str) -> Paths {
        let home =
            std::env::temp_dir().join(format!("sentinel-widget-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join(".config/sentinel")).unwrap();
        Paths::from_vars(Some(home.to_str().unwrap()), None, None)
    }

    fn write_token(paths: &Paths, token: &str) {
        std::fs::write(paths.token_file(), token).unwrap();
    }

    fn read_headers(sock: &mut std::net::TcpStream) -> String {
        sock.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        let mut buf = Vec::new();
        let mut tmp = [0u8; 512];
        while !buf.windows(4).any(|w| w == b"\r\n\r\n") {
            let n = sock.read(&mut tmp).unwrap();
            assert!(n > 0, "client closed before headers");
            buf.extend_from_slice(&tmp[..n]);
        }
        String::from_utf8(buf).unwrap()
    }

    #[test]
    fn sends_bearer_token() {
        let paths = temp_paths("bearer");
        write_token(&paths, "sekret");
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = thread::spawn(move || {
            let (mut sock, _) = listener.accept().unwrap();
            let headers = read_headers(&mut sock);
            let body = "event: snapshot\ndata: {\"sessions\":[]}\n\n";
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nTransfer-Encoding: chunked\r\n\r\n{len:x}\r\n{body}\r\n0\r\n\r\n",
                len = body.len(),
            );
            sock.write_all(response.as_bytes()).unwrap();
            headers
        });
        let (tx, rx) = mpsc::channel();
        let _conn = connect_for(
            paths.clone(),
            Config {
                port,
                ..Config::default()
            },
            tx,
            |_| Ownership::Mine,
            Duration::from_secs(2),
            Duration::from_millis(50),
        );
        let update = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        match update {
            Update::Event(StreamEvent::Snapshot(body)) => assert!(body.sessions.is_empty()),
            other => panic!("expected snapshot, got a different update: {other:?}"),
        }
        let headers = server.join().unwrap();
        assert!(
            headers.contains("Authorization: Bearer sekret"),
            "{headers}"
        );
        let _ = std::fs::remove_dir_all(&paths.home);
    }

    #[test]
    fn other_uid_port_sends_no_token() {
        let paths = temp_paths("other-uid");
        write_token(&paths, "sekret");
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let (tx, rx) = mpsc::channel();
        let _conn = connect_for(
            paths.clone(),
            Config {
                port,
                ..Config::default()
            },
            tx,
            |_| Ownership::Other,
            SILENCE,
            Duration::from_millis(30),
        );
        assert!(matches!(
            rx.recv_timeout(Duration::from_secs(1)).unwrap(),
            Update::Down
        ));
        thread::sleep(Duration::from_millis(80));
        let err = listener.accept().unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::WouldBlock);
        let _ = std::fs::remove_dir_all(&paths.home);
    }

    #[test]
    fn retries_every_two_seconds_when_down() {
        let hits = Arc::new(Mutex::new(Vec::new()));
        let record = Arc::clone(&hits);
        let (tx, _rx) = mpsc::channel();
        let _conn = connect_for(
            temp_paths("retry"),
            Config {
                port: 1,
                ..Config::default()
            },
            tx,
            move |_| {
                record.lock().unwrap().push(Instant::now());
                Ownership::Absent
            },
            SILENCE,
            RETRY,
        );
        let started = Instant::now();
        let gap = loop {
            let hits = hits.lock().unwrap();
            if hits.len() >= 2 {
                break hits[1].saturating_duration_since(hits[0]);
            }
            drop(hits);
            assert!(
                started.elapsed() < Duration::from_secs(5),
                "no second attempt"
            );
            thread::sleep(Duration::from_millis(20));
        };
        assert!(
            (Duration::from_millis(1700)..Duration::from_millis(3500)).contains(&gap),
            "retry was not 2s: {gap:?}"
        );
        assert_eq!(RETRY, Duration::from_secs(2));
    }

    #[test]
    fn silent_stream_reconnects() {
        assert_eq!(SILENCE, Duration::from_secs(45));
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = thread::spawn(move || {
            let (mut first, _) = listener.accept().unwrap();
            let _ = read_headers(&mut first);
            first
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nTransfer-Encoding: chunked\r\n\r\n")
                .unwrap();
            let (mut second, _) = listener.accept().unwrap();
            let headers = read_headers(&mut second);
            second
                .write_all(
                    b"HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                )
                .unwrap();
            headers
        });
        let paths = temp_paths("silent");
        write_token(&paths, "sekret");
        let (tx, rx) = mpsc::channel();
        let _conn = connect_for(
            paths.clone(),
            Config {
                port,
                ..Config::default()
            },
            tx,
            |_| Ownership::Mine,
            Duration::from_millis(200),
            Duration::from_millis(50),
        );
        assert!(matches!(
            rx.recv_timeout(Duration::from_secs(2)).unwrap(),
            Update::Down
        ));
        assert!(
            matches!(
                rx.recv_timeout(Duration::from_secs(2)).unwrap(),
                Update::Down
            ),
            "401 should report Down"
        );
        let headers = server.join().unwrap();
        assert!(
            headers.contains("Authorization: Bearer sekret"),
            "{headers}"
        );
        let _ = std::fs::remove_dir_all(&paths.home);
    }

    #[test]
    fn checks_owner_on_every_reconnect() {
        let log = Arc::new(Mutex::new(Vec::new()));
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let record = Arc::clone(&log);
        let server = thread::spawn(move || {
            for _ in 0..2 {
                let (mut sock, _) = listener.accept().unwrap();
                record.lock().unwrap().push("accept");
                let _ = read_headers(&mut sock);
            }
        });
        let paths = temp_paths("recheck");
        write_token(&paths, "sekret");
        let record = Arc::clone(&log);
        let (tx, _rx) = mpsc::channel();
        let conn = connect_for(
            paths.clone(),
            Config {
                port,
                ..Config::default()
            },
            tx,
            move |_| {
                record.lock().unwrap().push("check");
                Ownership::Mine
            },
            Duration::from_secs(2),
            Duration::from_millis(30),
        );
        let started = Instant::now();
        loop {
            let accepts = log
                .lock()
                .unwrap()
                .iter()
                .filter(|e| **e == "accept")
                .count();
            if accepts >= 2 {
                break;
            }
            assert!(
                started.elapsed() < Duration::from_secs(3),
                "no second connection"
            );
            thread::sleep(Duration::from_millis(20));
        }
        drop(conn);
        server.join().unwrap();
        let events = log.lock().unwrap().clone();
        let mut checks = 0;
        let mut accepts = 0;
        let mut armed = false;
        for event in &events {
            match *event {
                "check" => {
                    checks += 1;
                    armed = true;
                }
                "accept" => {
                    assert!(armed, "connection without a new owner check: {events:?}");
                    armed = false;
                    accepts += 1;
                }
                _ => {}
            }
        }
        assert_eq!(accepts, 2, "{events:?}");
        assert!(checks >= accepts, "{events:?}");
        let _ = std::fs::remove_dir_all(&paths.home);
    }

    #[test]
    fn closed_socket_emits_the_event_then_down() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = thread::spawn(move || {
            let (mut sock, _) = listener.accept().unwrap();
            let _ = read_headers(&mut sock);
            let body = "event: snapshot\ndata: {\"sessions\":[]}\n\n";
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nTransfer-Encoding: chunked\r\n\r\n{:x}\r\n{body}\r\n0\r\n\r\n",
                body.len()
            );
            sock.write_all(response.as_bytes()).unwrap();
        });
        let paths = temp_paths("closed");
        write_token(&paths, "sekret");
        let (tx, rx) = mpsc::channel();
        let _conn = connect_for(
            paths.clone(),
            Config {
                port,
                ..Config::default()
            },
            tx,
            |_| Ownership::Mine,
            Duration::from_secs(2),
            Duration::from_millis(50),
        );
        match rx.recv_timeout(Duration::from_secs(2)).unwrap() {
            Update::Event(StreamEvent::Snapshot(body)) => assert!(body.sessions.is_empty()),
            other => panic!("expected snapshot, got {other:?}"),
        }
        assert!(matches!(
            rx.recv_timeout(Duration::from_secs(2)).unwrap(),
            Update::Down
        ));
        server.join().unwrap();
        let _ = std::fs::remove_dir_all(&paths.home);
    }

    #[test]
    fn missing_token_reports_down_without_connecting() {
        let paths = temp_paths("missing-token");
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let (tx, rx) = mpsc::channel();
        let _conn = connect_for(
            paths.clone(),
            Config {
                port,
                ..Config::default()
            },
            tx,
            |_| Ownership::Mine,
            SILENCE,
            Duration::from_millis(30),
        );
        assert!(matches!(
            rx.recv_timeout(Duration::from_secs(1)).unwrap(),
            Update::Down
        ));
        match listener.accept() {
            Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {}
            other => panic!("token-less client opened a socket: {other:?}"),
        }
        let _ = std::fs::remove_dir_all(&paths.home);
    }

    #[test]
    fn drop_returns_while_the_read_is_blocked() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let reading = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&reading);
        let server = thread::spawn(move || {
            let (mut sock, _) = listener.accept().unwrap();
            let _ = read_headers(&mut sock);
            flag.store(true, Ordering::Relaxed);
            sock.write_all(
                b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nTransfer-Encoding: chunked\r\n\r\n",
            )
            .unwrap();
            thread::sleep(Duration::from_secs(1));
        });
        let paths = temp_paths("drop");
        write_token(&paths, "sekret");
        let (tx, _rx) = mpsc::channel();
        let conn = connect_for(
            paths.clone(),
            Config {
                port,
                ..Config::default()
            },
            tx,
            |_| Ownership::Mine,
            Duration::from_secs(2),
            Duration::from_secs(2),
        );
        let started = Instant::now();
        while !reading.load(Ordering::Relaxed) {
            assert!(
                started.elapsed() < Duration::from_secs(2),
                "never connected"
            );
            thread::sleep(Duration::from_millis(10));
        }
        let dropping = Instant::now();
        drop(conn);
        assert!(
            dropping.elapsed() < Duration::from_millis(500),
            "drop joined the blocked read"
        );
        server.join().unwrap();
        let _ = std::fs::remove_dir_all(&paths.home);
    }
}
