//! In-process daemon on 127.0.0.1:0 with a `FakeNotifier`, and a raw HTTP client.
#![allow(dead_code)]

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
        let ctx = Ctx::new(
            cfg,
            TOKEN.to_string(),
            fake.clone(),
            EventLog::new(&paths),
        );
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

pub fn stop_event_json(session_id: &str, cwd: &str, last: &str) -> String {
    serde_json::json!({
        "session_id": session_id,
        "cwd": cwd,
        "hook_event": "Stop",
        "last_assistant_message": last,
    })
    .to_string()
}
