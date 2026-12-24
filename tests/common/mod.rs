//! In-process daemon on 127.0.0.1:0 with a `FakeNotifier`, and a raw HTTP client.
#![allow(dead_code)]

pub mod opencode_plugin;

use sentinel::config::{Config, Paths};
use sentinel::daemon::server::{serve, Ctx};
use sentinel::daemon::state::State;
use sentinel::eventlog::EventLog;
use sentinel::notifier::FakeNotifier;
use sentinel::protocol::NotificationSpec;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{oneshot, Mutex};
use tokio::task::JoinHandle;

pub const TOKEN: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

/// Unique temp `Paths` for one test.
pub fn temp_paths(tag: &str) -> Paths {
    static N: AtomicU32 = AtomicU32::new(0);
    let root = std::env::temp_dir().join(format!(
        "sentinel-it-{tag}-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = std::fs::remove_dir_all(&root);
    Paths::from_vars(Some(root.to_str().unwrap()), None, None)
}

pub fn config(timeout_secs: u64) -> Config {
    Config {
        port: 0,
        timeout_secs,
        session_ttl_mins: 60,
    }
}

pub struct Daemon {
    pub addr: SocketAddr,
    pub fake: Arc<FakeNotifier>,
    pub state: Arc<Mutex<State>>,
    pub paths: Paths,
    stop: Option<oneshot::Sender<()>>,
    task: Option<JoinHandle<std::io::Result<()>>>,
}

impl Daemon {
    pub async fn start(tag: &str, cfg: Config) -> Daemon {
        Daemon::start_with(temp_paths(tag), cfg).await
    }

    pub async fn start_with(paths: Paths, cfg: Config) -> Daemon {
        let fake = Arc::new(FakeNotifier::new());
        let ctx = Ctx::new(cfg, TOKEN.to_string(), fake.clone(), EventLog::new(&paths));
        let state = ctx.state.clone();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let (stop, stopped) = oneshot::channel::<()>();
        let task = tokio::spawn(serve(listener, ctx, async {
            let _ = stopped.await;
        }));
        Daemon {
            addr,
            fake,
            state,
            paths,
            stop: Some(stop),
            task: Some(task),
        }
    }

    /// Request with the valid token.
    pub async fn call(&self, method: &str, path: &str, body: Option<&str>) -> (u16, String) {
        let auth = format!("Bearer {TOKEN}");
        http(self.addr, method, path, Some(&auth), body).await
    }

    /// Waits until at least `n` notifications were shown; panics after `within`.
    pub async fn wait_shown(&self, n: usize, within: Duration) -> Vec<(u32, NotificationSpec)> {
        let t = Instant::now();
        loop {
            let shown = self.fake.shown();
            if shown.len() >= n {
                return shown;
            }
            assert!(
                t.elapsed() < within,
                "only {} of {n} notifications shown within {within:?}",
                shown.len()
            );
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    }

    /// Signals shutdown and waits for `serve` to return.
    pub async fn stop(mut self) {
        if let Some(s) = self.stop.take() {
            let _ = s.send(());
        }
        if let Some(t) = self.task.take() {
            t.await.unwrap().unwrap();
        }
    }

    /// Lines of `events.jsonl`, parsed.
    pub fn log_lines(&self) -> Vec<serde_json::Value> {
        std::fs::read_to_string(self.paths.events_file())
            .unwrap_or_default()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }
}

impl Drop for Daemon {
    fn drop(&mut self) {
        if let Some(s) = self.stop.take() {
            let _ = s.send(());
        }
        let _ = std::fs::remove_dir_all(&self.paths.home);
    }
}

pub fn request_text(method: &str, path: &str, auth: Option<&str>, body: Option<&str>) -> String {
    let body = body.unwrap_or("");
    let mut req = format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n",
        body.len()
    );
    if let Some(a) = auth {
        req.push_str(&format!("Authorization: {a}\r\n"));
    }
    req.push_str("\r\n");
    req.push_str(body);
    req
}

/// One HTTP/1.1 request on a fresh connection; returns status and body.
pub async fn http(
    addr: SocketAddr,
    method: &str,
    path: &str,
    auth: Option<&str>,
    body: Option<&str>,
) -> (u16, String) {
    let mut s = TcpStream::connect(addr).await.unwrap();
    s.write_all(request_text(method, path, auth, body).as_bytes())
        .await
        .unwrap();
    let mut buf = Vec::new();
    s.read_to_end(&mut buf).await.unwrap();
    parse_response(&String::from_utf8(buf).unwrap())
}

pub fn parse_response(raw: &str) -> (u16, String) {
    let status = raw
        .split(' ')
        .nth(1)
        .and_then(|c| c.parse().ok())
        .unwrap_or_else(|| panic!("bad response: {raw:?}"));
    let body = raw.split_once("\r\n\r\n").map(|x| x.1).unwrap_or("");
    (status, body.to_string())
}

pub fn permission_json(session_id: &str, cwd: &str, command: &str, suggestions: bool) -> String {
    let suggestions = if suggestions {
        serde_json::json!([{
            "type": "addRules",
            "rules": [{ "toolName": "Bash", "ruleContent": "npm run test:*" }],
            "behavior": "allow",
            "destination": "localSettings"
        }])
    } else {
        serde_json::json!([])
    };
    serde_json::json!({
        "session_id": session_id,
        "cwd": cwd,
        "hook_event": "PermissionRequest",
        "tool": "Bash",
        "input": { "command": command },
        "permission_suggestions": suggestions,
    })
    .to_string()
}

/// One named SSE event. Comments (`: ping`) are skipped.
#[derive(Debug)]
pub struct SseEvent {
    pub event: String,
    pub data: String,
}

/// Keeps `GET /v1/stream` open and yields events as they arrive.
pub struct SseClient {
    sock: TcpStream,
    raw: Vec<u8>,
    body: String,
    chunked: bool,
    headers_done: bool,
    status: u16,
}

impl SseClient {
    pub async fn open(addr: SocketAddr) -> SseClient {
        let mut sock = TcpStream::connect(addr).await.unwrap();
        let req = format!(
            "GET /v1/stream HTTP/1.1\r\nHost: 127.0.0.1\r\nAccept: text/event-stream\r\nAuthorization: Bearer {TOKEN}\r\n\r\n"
        );
        sock.write_all(req.as_bytes()).await.unwrap();
        let mut client = SseClient {
            sock,
            raw: Vec::new(),
            body: String::new(),
            chunked: false,
            headers_done: false,
            status: 0,
        };
        client.read_headers().await;
        assert_eq!(client.status, 200, "stream status");
        client
    }

    /// Next `event`/`data` pair, or panic when `within` elapses.
    pub async fn next_event(&mut self, within: Duration) -> SseEvent {
        let deadline = Instant::now() + within;
        loop {
            if let Some(event) = self.pop_event() {
                return event;
            }
            assert!(
                Instant::now() < deadline,
                "no sse event within {within:?}; body {:?}",
                self.body
            );
            let left = deadline.saturating_duration_since(Instant::now());
            self.read_some(left).await;
        }
    }

    /// Reads until the server closes the stream; `true` when it closed within `within`.
    pub async fn read_to_end(&mut self, within: Duration) -> bool {
        let deadline = Instant::now() + within;
        let mut buf = [0u8; 4096];
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return false;
            }
            match tokio::time::timeout(left, self.sock.read(&mut buf)).await {
                Ok(Ok(0)) => return true,
                Ok(Ok(n)) => {
                    self.raw.extend_from_slice(&buf[..n]);
                    if self.headers_done {
                        self.drain_body();
                    }
                }
                Ok(Err(_)) => return true,
                Err(_) => return false,
            }
        }
    }

    async fn read_headers(&mut self) {
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            if let Some(split) = find_subsequence(&self.raw, b"\r\n\r\n") {
                let head = String::from_utf8_lossy(&self.raw[..split]).into_owned();
                self.status = head
                    .split(' ')
                    .nth(1)
                    .and_then(|c| c.parse().ok())
                    .unwrap_or(0);
                self.chunked = head
                    .to_ascii_lowercase()
                    .contains("transfer-encoding: chunked");
                let rest = self.raw[split + 4..].to_vec();
                self.raw = rest;
                self.headers_done = true;
                self.drain_body();
                return;
            }
            assert!(Instant::now() < deadline, "no http headers");
            self.read_some(deadline.saturating_duration_since(Instant::now()))
                .await;
        }
    }

    async fn read_some(&mut self, within: Duration) {
        let mut buf = [0u8; 4096];
        let n = tokio::time::timeout(within, self.sock.read(&mut buf))
            .await
            .unwrap_or_else(|_| panic!("sse read timed out"))
            .unwrap();
        assert!(n > 0, "sse connection closed");
        self.raw.extend_from_slice(&buf[..n]);
        if self.headers_done {
            self.drain_body();
        }
    }

    fn drain_body(&mut self) {
        if !self.chunked {
            self.body
                .push_str(&String::from_utf8_lossy(&std::mem::take(&mut self.raw)));
            return;
        }
        loop {
            let Some(line_end) = find_subsequence(&self.raw, b"\r\n") else {
                return;
            };
            let line = std::str::from_utf8(&self.raw[..line_end]).unwrap();
            let size = usize::from_str_radix(line.split(';').next().unwrap().trim(), 16).unwrap();
            let start = line_end + 2;
            if self.raw.len() < start + size + 2 {
                return;
            }
            let data = self.raw[start..start + size].to_vec();
            self.raw.drain(..start + size + 2);
            self.body.push_str(&String::from_utf8_lossy(&data));
            if size == 0 {
                return;
            }
        }
    }

    fn pop_event(&mut self) -> Option<SseEvent> {
        let split = self.body.find("\n\n")?;
        let block = self.body[..split].to_string();
        self.body = self.body[split + 2..].to_string();
        let mut event = String::new();
        let mut data = String::new();
        for line in block.lines() {
            if let Some(rest) = line.strip_prefix("event:") {
                event = rest.trim().to_string();
            } else if let Some(rest) = line.strip_prefix("data:") {
                if !data.is_empty() {
                    data.push('\n');
                }
                data.push_str(rest.trim_start());
            }
        }
        if event.is_empty() && data.is_empty() {
            return self.pop_event();
        }
        Some(SseEvent { event, data })
    }
}

fn find_subsequence(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

pub fn stop_event_json(session_id: &str, cwd: &str, last: &str) -> String {
    serde_json::json!({
        "session_id": session_id,
        "cwd": cwd,
        "hook_event": "Stop",
        "last_assistant_message": last,
    })
    .to_string()
}
