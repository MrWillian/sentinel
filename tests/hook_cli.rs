//! The real `sentinel hook` process against the daemon (P1 Aprovar AC 1, 4-7;
//! P1 Terminou AC 1, 9; P2 Sempre permitir AC 1; Edge Cases 1-3).

mod common;

use common::*;
use sentinel::config::Paths;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use zbus::zvariant::OwnedValue;

const PERMISSION: &str = include_str!("fixtures/permission_request.json");
const STOP: &str = include_str!("fixtures/stop.json");

fn idle_notification() -> String {
    json!({
        "session_id": "abc123",
        "cwd": "/home/user/demo",
        "hook_event_name": "Notification",
        "message": "Claude is waiting for your input",
        "notification_type": "idle_prompt"
    })
    .to_string()
}

/// HOME for the hook: `config.json` with the daemon port and timeout, and the token.
fn hook_home(tag: &str, port: u16, timeout_secs: u64, with_token: bool) -> Paths {
    let paths = temp_paths(tag);
    std::fs::create_dir_all(&paths.config_dir).unwrap();
    std::fs::write(
        paths.config_file(),
        json!({ "port": port, "timeout_secs": timeout_secs }).to_string(),
    )
    .unwrap();
    if with_token {
        std::fs::write(paths.token_file(), TOKEN).unwrap();
    }
    paths
}

/// A port nobody else can take while the listener lives.
///
/// Under the full suite another test can grab a port the instant a probe
/// listener closes (2 in 12 before the fix). The listener stays bound until the
/// hook has been spawned; `release()` gives it up then, and the hook connects to
/// the port right after.
struct ReservedPort {
    listener: Option<TcpListener>,
    /// Kept after `release`, so the test can still name the number.
    number: u16,
}

impl ReservedPort {
    fn bind() -> ReservedPort {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let number = listener.local_addr().unwrap().port();
        ReservedPort {
            listener: Some(listener),
            number,
        }
    }

    fn port(&self) -> u16 {
        self.number
    }

    /// Closes the listener, leaving the number free for the hook.
    fn release(&mut self) {
        self.listener.take();
    }
}

impl Drop for ReservedPort {
    fn drop(&mut self) {
        self.listener.take();
    }
}

struct HookRun {
    status: ExitStatus,
    stdout: String,
    /// From spawn to exit.
    elapsed: Duration,
}

/// Spawns `sentinel hook` with `stdin` and waits for it on a blocking thread.
fn spawn_hook(paths: &Paths, stdin: &str) -> tokio::task::JoinHandle<HookRun> {
    let t = Instant::now();
    let child = Command::new(env!("CARGO_BIN_EXE_sentinel"))
        .arg("hook")
        .env_clear()
        .env("PATH", std::env::var("PATH").unwrap_or_default())
        .env("HOME", &paths.home)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    wait_for_hook(t, child, stdin)
}

/// Same, behind a fake `claude` process: the hook is its descendant, which is
/// how the chain walk finds the pid (AD-028). Returns the run, that pid and its
/// `starttime`, read while the fake is still alive.
fn spawn_hook_under_claude(
    paths: &Paths,
    stdin: &str,
    claude: &str,
) -> (tokio::task::JoinHandle<HookRun>, u32, u64) {
    let t = Instant::now();
    let child = Command::new(claude)
        .arg("-c")
        .arg(format!("\"{}\" hook", env!("CARGO_BIN_EXE_sentinel")))
        .env_clear()
        .env("PATH", std::env::var("PATH").unwrap_or_default())
        .env("HOME", &paths.home)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let pid = child.id();
    let starttime = starttime_of(pid).expect("the fake claude is alive");
    (wait_for_hook(t, child, stdin), pid, starttime)
}

/// Field 22 of `/proc/<pid>/stat`.
fn starttime_of(pid: u32) -> Option<u64> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let rest = &stat[stat.rfind(')')? + 1..];
    rest.split_whitespace().nth(19)?.parse().ok()
}

fn wait_for_hook(t: Instant, mut child: Child, stdin: &str) -> tokio::task::JoinHandle<HookRun> {
    let mut input = child.stdin.take().unwrap();
    input.write_all(stdin.as_bytes()).unwrap();
    drop(input);
    tokio::task::spawn_blocking(move || {
        let status = child.wait().unwrap();
        let elapsed = t.elapsed();
        let mut stdout = String::new();
        child
            .stdout
            .take()
            .unwrap()
            .read_to_string(&mut stdout)
            .unwrap();
        HookRun {
            status,
            stdout,
            elapsed,
        }
    })
}

/// Spawns the hook while `port` is still reserved, then releases it: the hook
/// has the number before anybody else can take it.
fn spawn_hook_reserved(
    paths: &Paths,
    stdin: &str,
    reserved: &mut ReservedPort,
) -> tokio::task::JoinHandle<HookRun> {
    let t = Instant::now();
    let child = Command::new(env!("CARGO_BIN_EXE_sentinel"))
        .arg("hook")
        .env_clear()
        .env("PATH", std::env::var("PATH").unwrap_or_default())
        .env("HOME", &paths.home)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    reserved.release();
    wait_for_hook(t, child, stdin)
}

async fn finish(h: tokio::task::JoinHandle<HookRun>, within: Duration) -> HookRun {
    tokio::time::timeout(within, h)
        .await
        .unwrap_or_else(|_| panic!("hook still running after {within:?}"))
        .unwrap()
}

fn stdout_json(run: &HookRun) -> Value {
    serde_json::from_str(run.stdout.trim()).unwrap_or_else(|e| panic!("{e}: {:?}", run.stdout))
}

fn assert_silent_success(run: &HookRun) {
    assert_eq!(run.status.code(), Some(0), "{:?}", run.status);
    assert_eq!(run.stdout, "", "hook printed a decision");
}

/// One request seen by `FakeHttp`.
#[derive(Debug, Clone)]
struct Seen {
    path: String,
    auth: Option<String>,
    body: String,
}

/// Minimal HTTP server: answers each path with a fixed status, body and delay.
struct FakeHttp {
    port: u16,
    seen: Arc<Mutex<Vec<Seen>>>,
}

impl FakeHttp {
    fn start(routes: Vec<(&'static str, u16, &'static str, Duration)>) -> FakeHttp {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let log = seen.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else { break };
                let routes = routes.clone();
                let log = log.clone();
                std::thread::spawn(move || serve_one(stream, &routes, &log));
            }
        });
        FakeHttp { port, seen }
    }

    fn seen(&self) -> Vec<Seen> {
        self.seen.lock().unwrap().clone()
    }
}

fn serve_one(
    stream: std::net::TcpStream,
    routes: &[(&'static str, u16, &'static str, Duration)],
    log: &Mutex<Vec<Seen>>,
) {
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let mut first = String::new();
    if reader.read_line(&mut first).is_err() || first.is_empty() {
        return;
    }
    let path = first.split(' ').nth(1).unwrap_or("").to_string();
    let mut headers = HashMap::new();
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        let (k, v) = line.split_once(':').unwrap();
        headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
    }
    let len: usize = headers
        .get("content-length")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let mut body = vec![0; len];
    reader.read_exact(&mut body).unwrap();
    log.lock().unwrap().push(Seen {
        path: path.clone(),
        auth: headers.get("authorization").cloned(),
        body: String::from_utf8(body).unwrap(),
    });
    let (status, text, delay) = routes
        .iter()
        .find(|r| r.0 == path)
        .map(|r| (r.1, r.2, r.3))
        .unwrap_or((404, "", Duration::ZERO));
    std::thread::sleep(delay);
    let mut stream = stream;
    let _ = write!(
        stream,
        "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
        text.len()
    );
}

/// Puts an executable named `claude` in a fresh dir: the chain walk finds it
/// by `comm`, which is the file name.
fn fake_claude_bin(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "sentinel-claude-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    std::os::unix::fs::symlink("/bin/sh", dir.join("claude")).unwrap();
    dir
}

#[tokio::test(flavor = "multi_thread")]
async fn hook_forwards_permission_request_fields() {
    let delay = Duration::from_millis(500);
    let server = FakeHttp::start(vec![
        ("/v1/health", 200, "ok", Duration::ZERO),
        ("/v1/permission", 200, r#"{"decision":"allow"}"#, delay),
    ]);
    let paths = hook_home("fwd", server.port, 120, true);
    // Behind a fake `claude`: the pid the daemon is told is that process, with
    // its `starttime`, not the hook's parent (AD-028).
    let claude_dir = fake_claude_bin("fwd");
    let (hook, claude_pid, starttime) = spawn_hook_under_claude(
        &paths,
        PERMISSION,
        claude_dir.join("claude").to_str().unwrap(),
    );
    let run = finish(hook, Duration::from_secs(5)).await;

    assert_eq!(run.status.code(), Some(0));
    // It waited for the daemon's answer and printed it.
    assert!(run.elapsed >= delay, "{:?}", run.elapsed);
    assert_eq!(
        stdout_json(&run)["hookSpecificOutput"]["decision"]["behavior"],
        "allow"
    );

    let seen = server.seen();
    let paths_seen: Vec<&str> = seen.iter().map(|s| s.path.as_str()).collect();
    assert_eq!(paths_seen, ["/v1/health", "/v1/permission"]);
    let auth = format!("Bearer {TOKEN}");
    assert!(seen.iter().all(|s| s.auth.as_deref() == Some(&auth)));
    let body: Value = serde_json::from_str(&seen[1].body).unwrap();
    assert_eq!(body["session_id"], "abc123");
    assert_eq!(body["cwd"], "/home/user/demo");
    assert_eq!(body["hook_event"], "PermissionRequest");
    assert_eq!(body["tool"], "Bash");
    assert_eq!(
        body["input"],
        json!({
            "command": "rm -rf node_modules",
            "description": "Remove node_modules directory"
        })
    );
    // The chain walk found the fake `claude`; its starttime came along too.
    assert_eq!(body["claude_pid"], claude_pid);
    assert_eq!(body["claude_starttime"], starttime);
    let _ = std::fs::remove_dir_all(&paths.home);
    let _ = std::fs::remove_dir_all(&claude_dir);
}

/// Runs the permission fixture `stdin` through the hook, clicks `key` on the
/// notification and returns the hook run and the daemon's log.
async fn click_through(tag: &str, stdin: &str, key: &str) -> (HookRun, Vec<Value>) {
    let d = Daemon::start(tag, config(120)).await;
    let paths = hook_home(tag, d.addr.port(), 120, true);
    let hook = spawn_hook(&paths, stdin);
    let shown = d.wait_shown(1, Duration::from_secs(5)).await;
    d.fake.click(shown[0].0, key);
    let run = finish(hook, Duration::from_secs(5)).await;
    let _ = std::fs::remove_dir_all(&paths.home);
    let log = d.log_lines();
    (run, log)
}

#[tokio::test(flavor = "multi_thread")]
async fn hook_prints_allow_after_approve_click() {
    let (run, log) = click_through("approve", PERMISSION, "approve").await;
    assert_eq!(run.status.code(), Some(0));
    assert_eq!(
        stdout_json(&run),
        json!({
            "hookSpecificOutput": {
                "hookEventName": "PermissionRequest",
                "decision": { "behavior": "allow" }
            }
        })
    );
    assert_eq!(log.last().unwrap()["decision"], "allow");
    assert_eq!(log.last().unwrap()["source"], "notification");
}

#[tokio::test(flavor = "multi_thread")]
async fn hook_prints_deny_with_reason_after_deny_click() {
    let (run, log) = click_through("deny", PERMISSION, "deny").await;
    assert_eq!(run.status.code(), Some(0));
    assert_eq!(
        stdout_json(&run),
        json!({
            "hookSpecificOutput": {
                "hookEventName": "PermissionRequest",
                "decision": {
                    "behavior": "deny",
                    "message": "Negado pelo usuário na notificação"
                }
            }
        })
    );
    assert_eq!(log.last().unwrap()["decision"], "deny");

    // The hook falls back to the same message, so check the daemon's own answer too.
    let d = Daemon::start("deny-daemon", config(120)).await;
    let addr = d.addr;
    let req = tokio::spawn(async move {
        let auth = format!("Bearer {TOKEN}");
        let body = permission_json("abc123", "/home/user/demo", "rm -rf build/", false);
        http(addr, "POST", "/v1/permission", Some(&auth), Some(&body)).await
    });
    let shown = d.wait_shown(1, Duration::from_secs(5)).await;
    d.fake.click(shown[0].0, "deny");
    let (status, body) = req.await.unwrap();
    assert_eq!(status, 200);
    assert_eq!(
        serde_json::from_str::<Value>(&body).unwrap(),
        json!({ "decision": "deny", "reason": "Negado pelo usuário na notificação" })
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn hook_prints_allow_with_user_settings_rules_after_always_click() {
    let mut input: Value = serde_json::from_str(PERMISSION).unwrap();
    input["tool_input"]["command"] = json!("npm run test:unit");
    input["permission_suggestions"] = json!([{
        "type": "addRules",
        "rules": [{ "toolName": "Bash", "ruleContent": "npm run test:*" }],
        "behavior": "allow",
        "destination": "localSettings"
    }]);
    let (run, log) = click_through("always", &input.to_string(), "always").await;
    assert_eq!(run.status.code(), Some(0));
    assert_eq!(
        stdout_json(&run),
        json!({
            "hookSpecificOutput": {
                "hookEventName": "PermissionRequest",
                "decision": {
                    "behavior": "allow",
                    "updatedPermissions": [{
                        "type": "addRules",
                        "rules": [{ "toolName": "Bash", "ruleContent": "npm run test:*" }],
                        "behavior": "allow",
                        "destination": "userSettings"
                    }]
                }
            }
        })
    );
    assert_eq!(log.last().unwrap()["decision"], "allow");
}

#[tokio::test(flavor = "multi_thread")]
async fn always_click_saves_only_the_shown_rule() {
    let mut input: Value = serde_json::from_str(PERMISSION).unwrap();
    input["tool_input"]["command"] = json!("npm run test:unit");
    input["permission_suggestions"] = json!([
        {
            "type": "addRules",
            "rules": [
                { "toolName": "Bash", "ruleContent": "npm run test:*" },
                { "toolName": "Bash", "ruleContent": "npm run lint" }
            ],
            "behavior": "allow",
            "destination": "localSettings"
        },
        {
            "type": "addRules",
            "rules": [{ "toolName": "WebSearch" }],
            "behavior": "allow",
            "destination": "session"
        }
    ]);
    let (run, log) = click_through("always-shown", &input.to_string(), "always").await;
    assert_eq!(run.status.code(), Some(0));
    let perms = &stdout_json(&run)["hookSpecificOutput"]["decision"]["updatedPermissions"];
    assert_eq!(
        perms,
        &json!([{
            "type": "addRules",
            "rules": [{ "toolName": "Bash", "ruleContent": "npm run test:*" }],
            "behavior": "allow",
            "destination": "userSettings"
        }])
    );
    assert_eq!(perms.as_array().map(|a| a.len()), Some(1));
    assert_eq!(perms[0]["rules"].as_array().map(|a| a.len()), Some(1));
    assert!(!run.stdout.contains("npm run lint"));
    assert!(!run.stdout.contains("WebSearch"));
    assert_eq!(log.last().unwrap()["decision"], "allow");
}

#[tokio::test(flavor = "multi_thread")]
async fn timeout_yields_no_decision_and_closes_notification() {
    let d = Daemon::start("timeout", config(1)).await;
    let paths = hook_home("timeout", d.addr.port(), 1, true);
    let hook = spawn_hook(&paths, PERMISSION);
    let shown = d.wait_shown(1, Duration::from_secs(5)).await;
    let run = finish(hook, Duration::from_secs(6)).await;

    assert_silent_success(&run);
    assert!(run.elapsed >= Duration::from_secs(1), "{:?}", run.elapsed);
    assert_eq!(d.fake.closed(), vec![shown[0].0]);
    assert!(d.fake.open().is_empty());
    let last = d.log_lines().pop().unwrap();
    assert_eq!(last["decision"], Value::Null);
    assert_eq!(last["source"], "timeout");
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[tokio::test(flavor = "multi_thread")]
async fn hook_exits_zero_silently_when_daemon_down_or_broken() {
    let limit = Duration::from_secs(1);
    let down = hook_home("down", ReservedPort::bind().port(), 120, true);
    let broken_health = FakeHttp::start(vec![
        ("/v1/health", 500, "boom", Duration::ZERO),
        (
            "/v1/permission",
            200,
            r#"{"decision":"allow"}"#,
            Duration::ZERO,
        ),
    ]);
    let broken_permission = FakeHttp::start(vec![
        ("/v1/health", 200, "ok", Duration::ZERO),
        ("/v1/permission", 500, "boom", Duration::ZERO),
    ]);
    let bad_json = FakeHttp::start(vec![
        ("/v1/health", 200, "ok", Duration::ZERO),
        ("/v1/permission", 200, "{not json", Duration::ZERO),
    ]);
    let cases = [
        (
            "health 500",
            hook_home("h500", broken_health.port, 120, true),
        ),
        (
            "permission 500",
            hook_home("p500", broken_permission.port, 120, true),
        ),
        (
            "invalid json",
            hook_home("badjson", bad_json.port, 120, true),
        ),
    ];
    for (name, paths) in &cases {
        let run = finish(spawn_hook(paths, PERMISSION), Duration::from_secs(5)).await;
        assert_silent_success(&run);
        assert!(run.elapsed <= limit, "{name}: {:?}", run.elapsed);
        let _ = std::fs::remove_dir_all(&paths.home);
    }

    // Refused: a closed port. Its number stays reserved while the hook spawns,
    // so another test cannot bind it first (B3 of the review).
    let mut reserved = ReservedPort::bind();
    let handle = spawn_hook_reserved(&down, PERMISSION, &mut reserved);
    let run = finish(handle, Duration::from_secs(5)).await;
    assert_silent_success(&run);
    assert!(run.elapsed <= limit, "{:?}", run.elapsed);
    let _ = std::fs::remove_dir_all(&down.home);
}

/// A thief that grabs the number the instant it is free. `spawn_hook` used to
/// free the port before spawning the hook, and under load another test won the
/// window (2 in 12); `spawn_hook_reserved` holds it until the hook exists.
#[tokio::test(flavor = "multi_thread")]
async fn the_port_stays_reserved_until_the_hook_is_spawned() {
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::Arc;

    let reserved = ReservedPort::bind();
    let port = reserved.port();
    let stop = Arc::new(AtomicBool::new(false));
    let stolen = Arc::new(AtomicUsize::new(0));
    let thief = {
        let stop = Arc::clone(&stop);
        let stolen = Arc::clone(&stolen);
        std::thread::spawn(move || {
            while !stop.load(Ordering::Relaxed) {
                if let Ok(listener) = TcpListener::bind(("127.0.0.1", port)) {
                    stolen.fetch_add(1, Ordering::SeqCst);
                    drop(listener);
                }
            }
        })
    };
    // While the reservation lives, the thief must never get the number.
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(
        stolen.load(Ordering::SeqCst),
        0,
        "the thief took a reserved port"
    );
    let mut reserved = reserved;
    reserved.release();
    stop.store(true, Ordering::Relaxed);
    thief.join().unwrap();
    // Released on purpose, so the number is free again for the caller.
    assert!(
        TcpListener::bind(("127.0.0.1", port)).is_ok(),
        "the release left the number unusable"
    );
}

/// The hook spawned while the number is held gets a refused connection, never
/// a stranger's server: the listener is let go only after the child exists.
#[tokio::test(flavor = "multi_thread")]
async fn a_closed_port_is_released_only_after_the_hook_spawns() {
    let limit = Duration::from_secs(1);
    let mut reserved = ReservedPort::bind();
    let paths = hook_home("reserved-port", reserved.port(), 120, true);
    let handle = spawn_hook_reserved(&paths, STOP, &mut reserved);
    let run = finish(handle, Duration::from_secs(5)).await;
    assert_silent_success(&run);
    assert!(run.elapsed <= limit, "{:?}", run.elapsed);
    // The listener is gone: nothing listens on the number any more.
    assert!(
        std::net::TcpStream::connect(("127.0.0.1", reserved.port())).is_err(),
        "the probe listener still holds the port"
    );
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[tokio::test(flavor = "multi_thread")]
async fn hook_event_returns_within_100ms() {
    let d = Daemon::start("event", config(120)).await;
    // The notification takes 2 s; the hook must not wait for it.
    d.fake.set_delay(Duration::from_secs(2));
    let paths = hook_home("event", d.addr.port(), 120, true);
    for (stdin, event) in [
        (STOP.to_string(), "Stop"),
        (idle_notification(), "Notification"),
    ] {
        let run = finish(spawn_hook(&paths, &stdin), Duration::from_secs(5)).await;
        assert_silent_success(&run);
        assert!(
            run.elapsed <= Duration::from_millis(100),
            "{event}: {:?}",
            run.elapsed
        );
        let st = d.state.lock().await;
        assert_eq!(st.session("abc123").unwrap().last_event, event);
    }
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[tokio::test(flavor = "multi_thread")]
async fn hook_event_exits_zero_silently_when_daemon_down() {
    let mut reserved = ReservedPort::bind();
    let paths = hook_home("eventdown", reserved.port(), 120, true);
    for stdin in [STOP.to_string(), idle_notification()] {
        let run = finish(
            spawn_hook_reserved(&paths, &stdin, &mut reserved),
            Duration::from_secs(5),
        )
        .await;
        assert_silent_success(&run);
        assert!(
            run.elapsed <= Duration::from_millis(100),
            "{:?}",
            run.elapsed
        );
    }
    let _ = std::fs::remove_dir_all(&paths.home);
}

/// No session, no notification: the daemon never heard of the hook.
async fn assert_daemon_untouched(d: &Daemon) {
    assert!(d.fake.shown().is_empty());
    assert!(d.state.lock().await.snapshot().sessions.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn hook_invalid_stdin_exits_zero_silently() {
    let d = Daemon::start("badstdin", config(120)).await;
    let paths = hook_home("badstdin", d.addr.port(), 120, true);
    for stdin in ["{not json", "", "[1, 2]"] {
        let run = finish(spawn_hook(&paths, stdin), Duration::from_secs(5)).await;
        assert_silent_success(&run);
    }
    assert_daemon_untouched(&d).await;
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[tokio::test(flavor = "multi_thread")]
async fn hook_missing_token_exits_zero_silently() {
    let d = Daemon::start("notoken", config(120)).await;
    let missing = hook_home("notoken", d.addr.port(), 120, false);
    // Unreadable: a directory where the token file should be.
    let unreadable = hook_home("dirtoken", d.addr.port(), 120, false);
    std::fs::create_dir_all(unreadable.token_file()).unwrap();
    for paths in [&missing, &unreadable] {
        for stdin in [PERMISSION, STOP] {
            let run = finish(spawn_hook(paths, stdin), Duration::from_secs(5)).await;
            assert_silent_success(&run);
        }
        let _ = std::fs::remove_dir_all(&paths.home);
    }
    assert_daemon_untouched(&d).await;
}

/// A session bus of our own, for the real daemon process.
struct Bus {
    child: Child,
    address: String,
}

impl Bus {
    fn start(dir: &std::path::Path) -> Bus {
        std::fs::create_dir_all(dir).unwrap();
        let mut child = Command::new("dbus-daemon")
            .args(["--session", "--nofork", "--print-address=1"])
            .arg(format!("--address=unix:path={}", dir.join("bus").display()))
            .stdout(Stdio::piped())
            .spawn()
            .expect("dbus-daemon");
        let mut address = String::new();
        BufReader::new(child.stdout.take().unwrap())
            .read_line(&mut address)
            .unwrap();
        Bus {
            child,
            address: address.trim().to_string(),
        }
    }
}

impl Drop for Bus {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Notification server that records `Notify` calls and never clicks.
struct SilentServer {
    notified: Arc<Mutex<u32>>,
}

#[zbus::interface(name = "org.freedesktop.Notifications")]
impl SilentServer {
    #[allow(clippy::too_many_arguments)]
    fn notify(
        &self,
        _app_name: &str,
        _replaces_id: u32,
        _app_icon: &str,
        _summary: &str,
        _body: &str,
        _actions: Vec<String>,
        _hints: HashMap<String, OwnedValue>,
        _expire_timeout: i32,
    ) -> u32 {
        let mut n = self.notified.lock().unwrap();
        *n += 1;
        *n
    }

    fn close_notification(&self, _id: u32) {}
}

fn spawn_daemon(paths: &Paths, bus: &str) -> Child {
    Command::new(env!("CARGO_BIN_EXE_sentinel"))
        .arg("daemon")
        .env_clear()
        .env("PATH", std::env::var("PATH").unwrap_or_default())
        .env("HOME", &paths.home)
        .env("DBUS_SESSION_BUS_ADDRESS", bus)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap()
}

fn parse_response_result(raw: &str) -> Result<(u16, String), &'static str> {
    let (head, body) = raw
        .split_once("\r\n\r\n")
        .ok_or("resposta vazia ou incompleta")?;
    let status = head
        .split_whitespace()
        .nth(1)
        .and_then(|value| value.parse::<u16>().ok())
        .ok_or("status inválido")?;
    Ok((status, body.to_string()))
}

fn health_timeout(until: Instant) -> Result<Duration, &'static str> {
    let left = until.saturating_duration_since(Instant::now());
    if left.is_zero() {
        Err("prazo esgotado")
    } else {
        Ok(left.min(Duration::from_millis(250)))
    }
}

/// One health probe bounded operation by operation by a short timeout and the
/// overall deadline. A thief that listens and never answers times out; one
/// that accepts and closes yields an empty response. Both are "not ready yet"
/// errors, never a panic (the shared `parse_response` stays strict).
async fn try_health_with(
    addr: std::net::SocketAddr,
    auth: &str,
    deadline: Instant,
    probe_limit: Duration,
) -> Result<String, &'static str> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let probe_deadline = deadline.min(Instant::now() + probe_limit);
    let mut stream = tokio::time::timeout(
        health_timeout(probe_deadline)?,
        tokio::net::TcpStream::connect(addr),
    )
    .await
    .map_err(|_| "timeout ao conectar")?
    .map_err(|_| "conexão recusada")?;
    let request = request_text("GET", "/v1/health", Some(auth), None);
    tokio::time::timeout(
        health_timeout(probe_deadline)?,
        stream.write_all(request.as_bytes()),
    )
    .await
    .map_err(|_| "timeout ao escrever")?
    .map_err(|_| "falha ao escrever")?;
    let mut buf = Vec::new();
    tokio::time::timeout(
        health_timeout(probe_deadline)?,
        stream.read_to_end(&mut buf),
    )
    .await
    .map_err(|_| "timeout ao ler")?
    .map_err(|_| "falha ao ler")?;
    let raw = String::from_utf8(buf).map_err(|_| "resposta não é UTF-8")?;
    let (status, body) = parse_response_result(&raw)?;
    if status != 200 {
        return Err("status diferente de 200");
    }
    Ok(body)
}

async fn try_health(
    addr: std::net::SocketAddr,
    auth: &str,
    deadline: Instant,
) -> Result<String, &'static str> {
    try_health_with(addr, auth, deadline, Duration::from_millis(250)).await
}

/// Spawns the daemon on `*port` and waits until our own daemon answers
/// `/v1/health`. Between releasing the reserved port and the child binding it,
/// another test can take the number under load; when the child exits, retry on
/// a fresh free port (and rewrite the config the hook will read).
async fn spawn_daemon_reserved(
    paths: &Paths,
    bus: &str,
    port: &mut u16,
    timeout_secs: u64,
) -> Child {
    let overall = Instant::now();
    let deadline = overall + Duration::from_secs(20);
    let mut last: String;
    loop {
        let mut child = spawn_daemon(paths, bus);
        let started = Instant::now();
        loop {
            match std::fs::read_to_string(paths.token_file()) {
                Ok(token) => {
                    let auth = format!("Bearer {}", token.trim());
                    let addr: std::net::SocketAddr = ([127, 0, 0, 1], *port).into();
                    match try_health(addr, &auth, deadline).await {
                        Ok(body) if body == "ok" && child.try_wait().unwrap().is_none() => {
                            return child;
                        }
                        Ok(body) => last = format!("health respondeu {body:?}"),
                        Err(error) => last = format!("health: {error}"),
                    }
                }
                Err(_) => last = "token ainda não foi escrito".to_string(),
            }
            if let Some(status) = child.try_wait().unwrap() {
                if Instant::now() >= deadline {
                    panic!(
                        "daemon não ficou pronto em {:?} (porta {port}): saiu com {status}; último erro: {last}",
                        overall.elapsed()
                    );
                }
                last = format!("filho saiu com {status}");
                break;
            }
            if started.elapsed() >= Duration::from_secs(10) || Instant::now() >= deadline {
                let _ = child.kill();
                let _ = child.wait();
                panic!(
                    "daemon não ficou pronto em {:?} (porta {port}): {last}",
                    overall.elapsed()
                );
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        if Instant::now() >= deadline {
            panic!(
                "daemon não ficou pronto em {:?} (porta {port}): {last}",
                overall.elapsed()
            );
        }
        let mut reserved = ReservedPort::bind();
        *port = reserved.port();
        reserved.release();
        std::fs::write(
            paths.config_file(),
            json!({ "port": *port, "timeout_secs": timeout_secs }).to_string(),
        )
        .unwrap();
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn daemon_restart_releases_waiting_hook_without_decision() {
    // The daemon has to bind this exact number, so it is freed only after it
    // starts; `wait_until_ready` below polls the port.
    let mut reserved = ReservedPort::bind();
    let mut port = reserved.port();
    let paths = hook_home("restart", port, 30, false);
    let bus = Bus::start(&paths.home.join("bus"));
    let notified = Arc::new(Mutex::new(0));
    let _conn = zbus::connection::Builder::address(bus.address.as_str())
        .unwrap()
        .name("org.freedesktop.Notifications")
        .unwrap()
        .serve_at(
            "/org/freedesktop/Notifications",
            SilentServer {
                notified: notified.clone(),
            },
        )
        .unwrap()
        .build()
        .await
        .unwrap();
    reserved.release();
    let mut daemon = spawn_daemon_reserved(&paths, &bus.address, &mut port, 30).await;

    // Ready: token written and the port answers.
    let t = Instant::now();
    while std::fs::read_to_string(paths.token_file()).is_err()
        || std::net::TcpStream::connect(("127.0.0.1", port)).is_err()
    {
        assert!(t.elapsed() < Duration::from_secs(10), "daemon not ready");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }

    let hook = spawn_hook(&paths, PERMISSION);
    let t = Instant::now();
    while *notified.lock().unwrap() == 0 {
        assert!(t.elapsed() < Duration::from_secs(10), "no Notify");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert!(!hook.is_finished(), "hook did not wait for a decision");

    // The daemon dies without answering, and a new one takes its place.
    daemon.kill().unwrap();
    daemon.wait().unwrap();
    let mut restarted = spawn_daemon_reserved(&paths, &bus.address, &mut port, 30).await;
    let run = finish(hook, Duration::from_secs(5)).await;
    assert_silent_success(&run);

    let _ = restarted.kill();
    let _ = restarted.wait();
    drop(bus);
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[tokio::test(flavor = "multi_thread")]
async fn try_health_times_out_against_a_listener_that_never_responds() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let started = Instant::now();
    let err = try_health(
        addr,
        &format!("Bearer {TOKEN}"),
        started + Duration::from_millis(150),
    )
    .await
    .unwrap_err();
    assert!(err.contains("timeout"), "{err}");
    assert!(
        started.elapsed() < Duration::from_secs(1),
        "took {:?}",
        started.elapsed()
    );
    drop(listener);
}

#[tokio::test(flavor = "multi_thread")]
async fn try_health_reports_an_empty_response_from_a_closing_thief() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let (ready, opened) = std::sync::mpsc::channel();
    let thief = std::thread::spawn(move || {
        ready.send(()).unwrap();
        let (mut stream, _) = listener.accept().unwrap();
        let mut buf = [0u8; 1024];
        let _ = stream.read(&mut buf);
    });
    opened.recv().unwrap();
    let err = try_health_with(
        addr,
        &format!("Bearer {TOKEN}"),
        Instant::now() + Duration::from_secs(10),
        Duration::from_secs(5),
    )
    .await
    .unwrap_err();
    thief.join().unwrap();
    assert_eq!(err, "resposta vazia ou incompleta");
}

#[tokio::test(flavor = "multi_thread")]
async fn spawn_daemon_reserved_retries_a_port_stolen_by_a_silent_listener() {
    let mut reserved = ReservedPort::bind();
    let stolen = reserved.port();
    let mut port = stolen;
    let paths = hook_home("stolen-silent", port, 30, true);
    // The reservation itself becomes the thief: the port never opens a window
    // for another test of this binary to take it.
    let thief = reserved.listener.take().unwrap();
    let mut daemon =
        spawn_daemon_reserved(&paths, "unix:path=/nonexistent/sentinel-bus", &mut port, 30).await;
    assert_ne!(port, stolen, "the daemon should take a fresh port");
    let _ = daemon.kill();
    let _ = daemon.wait();
    drop(thief);
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[tokio::test(flavor = "multi_thread")]
async fn spawn_daemon_reserved_retries_a_port_stolen_by_a_closing_listener() {
    let mut reserved = ReservedPort::bind();
    let stolen = reserved.port();
    let mut port = stolen;
    let paths = hook_home("stolen-close", port, 30, true);
    // Keep the reserved listener bound as the thief; the child must fail its
    // bind while it is held, and only after the helper returns is the listener
    // released. The closing thief answers the health probe with an empty
    // connection close (accept, read, drop the stream) while still holding the
    // listener, so the daemon has to retry on a fresh port deterministically.
    let thief = reserved.listener.take().unwrap();
    let (accepted, accepted_rx) = std::sync::mpsc::channel();
    let (release, release_rx) = std::sync::mpsc::channel();
    let reader = std::thread::spawn(move || {
        let (mut stream, _) = thief.accept().unwrap();
        let mut buf = [0u8; 1024];
        let _ = stream.read(&mut buf);
        drop(stream);
        accepted.send(()).unwrap();
        let _ = release_rx.recv();
    });
    let mut daemon =
        spawn_daemon_reserved(&paths, "unix:path=/nonexistent/sentinel-bus", &mut port, 30).await;
    assert_ne!(port, stolen, "the daemon should take a fresh port");
    let _ = daemon.kill();
    let _ = daemon.wait();
    release.send(()).unwrap();
    accepted_rx.recv().unwrap();
    reader.join().unwrap();
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[tokio::test(flavor = "multi_thread")]
async fn user_prompt_submit_marks_rodando() {
    let d = Daemon::start("prompt", config(30)).await;
    let paths = hook_home("prompt", d.addr.port(), 30, true);
    let body = json!({
        "session_id": "s1",
        "cwd": "/home/u/alpha",
        "hook_event_name": "UserPromptSubmit"
    })
    .to_string();
    let run = finish(spawn_hook(&paths, &body), Duration::from_secs(2)).await;
    assert_silent_success(&run);
    let (status, raw) = d.call("GET", "/v1/sessions", None).await;
    assert_eq!(status, 200);
    let sessions: Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(sessions["sessions"][0]["id"], "s1");
    assert_eq!(sessions["sessions"][0]["state"], "rodando");
    assert!(
        d.fake.shown().is_empty(),
        "UserPromptSubmit showed a notification"
    );
    let _ = std::fs::remove_dir_all(&paths.home);
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn hook_malformed_user_prompt_submit_is_silent() {
    let d = Daemon::start("prompt-bad", config(30)).await;
    let paths = hook_home("prompt-bad", d.addr.port(), 30, true);
    let run = finish(spawn_hook(&paths, "{"), Duration::from_secs(2)).await;
    assert_silent_success(&run);
    let (_, raw) = d.call("GET", "/v1/sessions", None).await;
    let sessions: Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(sessions["sessions"].as_array().unwrap().len(), 0);
    let _ = std::fs::remove_dir_all(&paths.home);
    d.stop().await;
}
