//! The real `sentinel daemon` process (P1 Daemon AC 3, 9, 10; P2 Serviço AC 2).
//!
//! A private `dbus-daemon` with a fake `org.freedesktop.Notifications` service
//! (it records calls and never clicks) stands in for the desktop.

mod common;

use common::*;
use sentinel::config::Paths;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use zbus::zvariant::OwnedValue;

/// A session bus of our own.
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

#[derive(Default)]
struct Calls {
    notified: Vec<(u32, String)>,
    closed: Vec<u32>,
}

struct FakeServer {
    calls: Arc<Mutex<Calls>>,
}

#[zbus::interface(name = "org.freedesktop.Notifications")]
impl FakeServer {
    #[allow(clippy::too_many_arguments)]
    fn notify(
        &self,
        _app_name: &str,
        _replaces_id: u32,
        _app_icon: &str,
        summary: &str,
        _body: &str,
        _actions: Vec<String>,
        _hints: HashMap<String, OwnedValue>,
        _expire_timeout: i32,
    ) -> u32 {
        let mut c = self.calls.lock().unwrap();
        let id = c.notified.len() as u32 + 1;
        c.notified.push((id, summary.to_string()));
        id
    }

    fn close_notification(&self, id: u32) {
        self.calls.lock().unwrap().closed.push(id);
    }
}

/// Owns `org.freedesktop.Notifications` on the bus; keep the connection alive.
async fn notification_server(address: &str) -> (zbus::Connection, Arc<Mutex<Calls>>) {
    let calls = Arc::new(Mutex::new(Calls::default()));
    let conn = zbus::connection::Builder::address(address)
        .unwrap()
        .name("org.freedesktop.Notifications")
        .unwrap()
        .serve_at(
            "/org/freedesktop/Notifications",
            FakeServer {
                calls: calls.clone(),
            },
        )
        .unwrap()
        .build()
        .await
        .unwrap();
    (conn, calls)
}

fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

struct Proc {
    child: Child,
    paths: Paths,
    port: u16,
}

impl Proc {
    /// Starts `sentinel daemon` with HOME in a temp dir and the given bus.
    fn spawn(paths: Paths, port: u16, bus: Option<&str>) -> Proc {
        Proc::spawn_with_timeout(paths, port, bus, 30)
    }

    /// Like [`Self::spawn`], with a configurable request timeout.
    fn spawn_with_timeout(paths: Paths, port: u16, bus: Option<&str>, timeout_secs: u64) -> Proc {
        std::fs::create_dir_all(&paths.config_dir).unwrap();
        std::fs::write(
            paths.config_file(),
            json!({ "port": port, "timeout_secs": timeout_secs }).to_string(),
        )
        .unwrap();
        let child = Command::new(env!("CARGO_BIN_EXE_sentinel"))
            .arg("daemon")
            .env_clear()
            .env("PATH", std::env::var("PATH").unwrap_or_default())
            .env("HOME", &paths.home)
            .env(
                "DBUS_SESSION_BUS_ADDRESS",
                bus.unwrap_or("unix:path=/nonexistent/sentinel-bus"),
            )
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        Proc { child, paths, port }
    }

    fn addr(&self) -> std::net::SocketAddr {
        ([127, 0, 0, 1], self.port).into()
    }

    /// Waits for `/v1/health` to answer 200; returns the Bearer header.
    async fn ready(&self) -> String {
        let t = Instant::now();
        loop {
            if let Ok(token) = std::fs::read_to_string(self.paths.token_file()) {
                let auth = format!("Bearer {}", token.trim());
                if tokio::net::TcpStream::connect(self.addr()).await.is_ok() {
                    let (status, _) =
                        http(self.addr(), "GET", "/v1/health", Some(&auth), None).await;
                    assert_eq!(status, 200);
                    return auth;
                }
            }
            assert!(t.elapsed() < Duration::from_secs(5), "daemon not ready");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    fn wait_exit(&mut self, within: Duration) -> ExitStatus {
        let t = Instant::now();
        loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                return status;
            }
            assert!(
                t.elapsed() < within,
                "daemon still running after {within:?}"
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn signal(&self, sig: &str) {
        let ok = Command::new("sh")
            .arg("-c")
            .arg(format!("kill -{sig} {}", self.child.id()))
            .status()
            .unwrap()
            .success();
        assert!(ok);
    }
}

impl Drop for Proc {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.paths.home);
    }
}

/// Starts a bus, the fake notification server and the daemon.
async fn daemon_with_bus(tag: &str) -> (Proc, Bus, zbus::Connection, Arc<Mutex<Calls>>) {
    let paths = temp_paths(tag);
    let bus = Bus::start(&paths.home.join("bus"));
    let (conn, calls) = notification_server(&bus.address).await;
    let p = Proc::spawn(paths, free_port(), Some(&bus.address));
    (p, bus, conn, calls)
}

/// Like [`daemon_with_bus`], with a configurable request timeout.
async fn daemon_with_bus_timeout(
    tag: &str,
    timeout_secs: u64,
) -> (Proc, Bus, zbus::Connection, Arc<Mutex<Calls>>) {
    let paths = temp_paths(tag);
    let bus = Bus::start(&paths.home.join("bus"));
    let (conn, calls) = notification_server(&bus.address).await;
    let p = Proc::spawn_with_timeout(paths, free_port(), Some(&bus.address), timeout_secs);
    (p, bus, conn, calls)
}

async fn bus_connection(address: &str) -> zbus::Connection {
    zbus::connection::Builder::address(address)
        .unwrap()
        .build()
        .await
        .unwrap()
}

async fn emit_action(conn: &zbus::Connection, id: u32, key: &str) {
    conn.emit_signal(
        None::<&str>,
        "/org/freedesktop/Notifications",
        "org.freedesktop.Notifications",
        "ActionInvoked",
        &(id, key),
    )
    .await
    .unwrap();
}

async fn emit_closed(conn: &zbus::Connection, id: u32, reason: u32) {
    conn.emit_signal(
        None::<&str>,
        "/org/freedesktop/Notifications",
        "org.freedesktop.Notifications",
        "NotificationClosed",
        &(id, reason),
    )
    .await
    .unwrap();
}

async fn wait_notified(calls: &Arc<Mutex<Calls>>, n: usize) {
    let t = Instant::now();
    loop {
        if calls.lock().unwrap().notified.len() >= n {
            return;
        }
        assert!(t.elapsed() < Duration::from_secs(5), "no Notify");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

async fn pending_count(addr: std::net::SocketAddr, auth: &str) -> usize {
    let (_, sessions) = http(addr, "GET", "/v1/sessions", Some(auth), None).await;
    let v: Value = serde_json::from_str(&sessions).unwrap();
    v["sessions"]
        .as_array()
        .map(|sessions| {
            sessions
                .iter()
                .map(|s| s["pending"].as_array().map_or(0, Vec::len))
                .sum()
        })
        .unwrap_or(0)
}

#[tokio::test]
async fn daemon_exits_nonzero_naming_busy_port() {
    let busy = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = busy.local_addr().unwrap().port();
    let mut p = Proc::spawn(temp_paths("busy"), port, None);
    let status = p.wait_exit(Duration::from_secs(5));
    assert!(!status.success(), "{status:?}");
    let mut stderr = String::new();
    std::io::Read::read_to_string(p.child.stderr.as_mut().unwrap(), &mut stderr).unwrap();
    assert!(stderr.contains(&format!("porta {port} em uso")), "{stderr}");
}

/// Inodes of the process's sockets.
fn socket_inodes(pid: u32) -> HashSet<String> {
    std::fs::read_dir(format!("/proc/{pid}/fd"))
        .unwrap()
        .filter_map(|e| std::fs::read_link(e.ok()?.path()).ok())
        .filter_map(|l| {
            let l = l.to_string_lossy().to_string();
            l.strip_prefix("socket:[")?
                .strip_suffix(']')
                .map(str::to_string)
        })
        .collect()
}

/// `/proc/net/{tcp,udp}{,6}` address (hex) is loopback or unset.
fn loopback_or_any(hex_addr: &str) -> bool {
    let ip = hex_addr.split(':').next().unwrap();
    match ip.len() {
        // IPv4, little endian: 127.x.x.x ends in 7F.
        8 => ip.ends_with("7F") || ip == "00000000",
        // IPv6: ::1, ::ffff:127.x.x.x or ::.
        32 => {
            ip == "00000000000000000000000001000000"
                || (ip.starts_with("0000000000000000FFFF0000") && ip.ends_with("7F"))
                || ip.chars().all(|c| c == '0')
        }
        _ => false,
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn daemon_opens_only_loopback_sockets() {
    let (p, _bus, _conn, calls) = daemon_with_bus("loopback").await;
    let auth = p.ready().await;
    // A pending request keeps a client connection open while we look.
    let body = permission_json("s1", "/p/alpha", "ls", true);
    let addr = p.addr();
    let req = tokio::spawn(async move {
        http(addr, "POST", "/v1/permission", Some(&auth), Some(&body)).await
    });
    let t = Instant::now();
    while calls.lock().unwrap().notified.is_empty() {
        assert!(t.elapsed() < Duration::from_secs(5), "no Notify");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }

    let pid = p.child.id();
    let inodes = socket_inodes(pid);
    let mut inet = 0;
    for table in ["tcp", "tcp6", "udp", "udp6"] {
        let text = std::fs::read_to_string(format!("/proc/{pid}/net/{table}")).unwrap();
        for line in text.lines().skip(1) {
            let cols: Vec<&str> = line.split_whitespace().collect();
            if !inodes.contains(cols[9]) {
                continue;
            }
            inet += 1;
            assert!(
                loopback_or_any(cols[1]) && cols[1].split(':').next() != Some("00000000"),
                "{table} local {}",
                cols[1]
            );
            assert!(loopback_or_any(cols[2]), "{table} remote {}", cols[2]);
        }
    }
    // The listener and the accepted connection.
    assert!(inet >= 2, "found {inet} inet sockets");
    req.abort();
}

#[tokio::test(flavor = "multi_thread")]
async fn idle_daemon_rss_at_most_30_mb() {
    let (p, _bus, _conn, _calls) = daemon_with_bus("rss").await;
    p.ready().await;
    tokio::time::sleep(Duration::from_secs(1)).await;
    let status = std::fs::read_to_string(format!("/proc/{}/status", p.child.id())).unwrap();
    let kib: u64 = status
        .lines()
        .find_map(|l| l.strip_prefix("VmRSS:"))
        .and_then(|v| v.split_whitespace().next())
        .and_then(|v| v.parse().ok())
        .unwrap();
    // 30 MB = 30,000,000 bytes.
    assert!(kib * 1024 <= 30_000_000, "RSS {kib} KiB");
}

#[tokio::test(flavor = "multi_thread")]
async fn sigterm_answers_pending_with_null_and_exits() {
    let (mut p, _bus, _conn, calls) = daemon_with_bus("sigterm").await;
    let auth = p.ready().await;
    let body = permission_json("s1", "/p/alpha", "rm -rf build", true);
    let addr = p.addr();
    let hook_auth = auth.clone();
    let req = tokio::spawn(async move {
        http(
            addr,
            "POST",
            "/v1/permission",
            Some(&hook_auth),
            Some(&body),
        )
        .await
    });

    // The request waits for a click that never comes.
    let t = Instant::now();
    loop {
        let (_, sessions) = http(addr, "GET", "/v1/sessions", Some(&auth), None).await;
        let v: Value = serde_json::from_str(&sessions).unwrap();
        let pending = v["sessions"][0]["pending"].as_array().map_or(0, Vec::len);
        if pending == 1 && !calls.lock().unwrap().notified.is_empty() {
            break;
        }
        assert!(t.elapsed() < Duration::from_secs(5), "no pending request");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }

    p.signal("TERM");
    let (status, body) = tokio::time::timeout(Duration::from_secs(5), req)
        .await
        .expect("hook still waiting")
        .unwrap();
    assert_eq!(status, 200);
    assert_eq!(
        serde_json::from_str::<Value>(&body).unwrap(),
        json!({ "decision": null })
    );
    let exit = p.wait_exit(Duration::from_secs(5));
    assert!(exit.success(), "{exit:?}");
    let notified = calls.lock().unwrap().notified[0].0;
    assert_eq!(calls.lock().unwrap().closed, vec![notified]);
}

const FORGED_TIMEOUT_SECS: u64 = 2;

/// Posts a permission request and waits until the fake server recorded Notify.
async fn pending_permission(
    p: &Proc,
    auth: &str,
    calls: &Arc<Mutex<Calls>>,
) -> tokio::task::JoinHandle<(u16, String)> {
    let body = permission_json("s1", "/p/alpha", "ls", true);
    let addr = p.addr();
    let hook_auth = auth.to_string();
    let req = tokio::spawn(async move {
        http(
            addr,
            "POST",
            "/v1/permission",
            Some(&hook_auth),
            Some(&body),
        )
        .await
    });
    wait_notified(calls, 1).await;
    req
}

async fn assert_still_pending_then_timeout(
    addr: std::net::SocketAddr,
    auth: &str,
    req: tokio::task::JoinHandle<(u16, String)>,
) {
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert_eq!(pending_count(addr, auth).await, 1);
    let (status, body) = tokio::time::timeout(Duration::from_secs(FORGED_TIMEOUT_SECS + 3), req)
        .await
        .expect("hook still waiting")
        .unwrap();
    assert_eq!(status, 200);
    assert_eq!(
        serde_json::from_str::<Value>(&body).unwrap(),
        json!({ "decision": null })
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn forged_approve_from_other_connection_is_ignored() {
    let (p, bus, _server, calls) =
        daemon_with_bus_timeout("forged-approve", FORGED_TIMEOUT_SECS).await;
    let auth = p.ready().await;
    let req = pending_permission(&p, &auth, &calls).await;
    let id = calls.lock().unwrap().notified[0].0;
    let attacker = bus_connection(&bus.address).await;
    for key in ["approve", "deny", "always"] {
        emit_action(&attacker, id, key).await;
    }
    assert_still_pending_then_timeout(p.addr(), &auth, req).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn forged_click_before_link_is_dropped() {
    let (p, bus, _server, calls) =
        daemon_with_bus_timeout("forged-early", FORGED_TIMEOUT_SECS).await;
    let auth = p.ready().await;
    let attacker = bus_connection(&bus.address).await;
    emit_action(&attacker, 1, "approve").await;
    let req = pending_permission(&p, &auth, &calls).await;
    assert_eq!(calls.lock().unwrap().notified[0].0, 1);
    assert_still_pending_then_timeout(p.addr(), &auth, req).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn forged_close_from_other_connection_is_ignored() {
    let (p, bus, _server, calls) =
        daemon_with_bus_timeout("forged-close", FORGED_TIMEOUT_SECS).await;
    let auth = p.ready().await;
    let req = pending_permission(&p, &auth, &calls).await;
    let id = calls.lock().unwrap().notified[0].0;
    let attacker = bus_connection(&bus.address).await;
    emit_closed(&attacker, id, 2).await;
    assert_still_pending_then_timeout(p.addr(), &auth, req).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn approve_from_notification_server_allows() {
    let (p, _bus, server, calls) = daemon_with_bus("real-approve").await;
    let auth = p.ready().await;
    let req = pending_permission(&p, &auth, &calls).await;
    let id = calls.lock().unwrap().notified[0].0;
    emit_action(&server, id, "approve").await;
    let (status, body) = tokio::time::timeout(Duration::from_secs(5), req)
        .await
        .expect("hook still waiting")
        .unwrap();
    assert_eq!(status, 200);
    assert_eq!(
        serde_json::from_str::<Value>(&body).unwrap(),
        json!({ "decision": "allow" })
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn signals_follow_new_owner_of_notifications_name() {
    let (p, bus, first, calls) = daemon_with_bus("owner-change").await;
    let auth = p.ready().await;
    let req = pending_permission(&p, &auth, &calls).await;

    first
        .release_name("org.freedesktop.Notifications")
        .await
        .unwrap();
    let (second, calls2) = notification_server(&bus.address).await;
    tokio::time::sleep(Duration::from_millis(400)).await;

    let (status, body) = tokio::time::timeout(Duration::from_secs(5), req)
        .await
        .expect("old request should be answered on owner change")
        .unwrap();
    assert_eq!(status, 200);
    assert_eq!(
        serde_json::from_str::<Value>(&body).unwrap(),
        json!({ "decision": null })
    );

    let req2 = pending_permission(&p, &auth, &calls2).await;
    let id2 = calls2.lock().unwrap().notified[0].0;
    emit_action(&first, id2, "approve").await;
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert_eq!(pending_count(p.addr(), &auth).await, 1);

    emit_action(&second, id2, "approve").await;
    let (status, body) = tokio::time::timeout(Duration::from_secs(5), req2)
        .await
        .expect("hook still waiting")
        .unwrap();
    assert_eq!(status, 200);
    assert_eq!(
        serde_json::from_str::<Value>(&body).unwrap(),
        json!({ "decision": "allow" })
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn stale_click_does_not_approve_after_server_restart() {
    let (p, bus, first, _calls) = daemon_with_bus("stale-click").await;
    let auth = p.ready().await;
    tokio::time::sleep(Duration::from_millis(400)).await;

    emit_action(&first, 1, "approve").await;
    tokio::time::sleep(Duration::from_millis(400)).await;

    first
        .release_name("org.freedesktop.Notifications")
        .await
        .unwrap();
    let (_second, calls2) = notification_server(&bus.address).await;
    tokio::time::sleep(Duration::from_millis(400)).await;

    let _req = pending_permission(&p, &auth, &calls2).await;
    assert_eq!(calls2.lock().unwrap().notified[0].0, 1);
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert_eq!(pending_count(p.addr(), &auth).await, 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn owner_appearing_after_start_is_followed() {
    let paths = temp_paths("late-owner");
    let bus = Bus::start(&paths.home.join("bus"));
    let p = Proc::spawn(paths, free_port(), Some(&bus.address));
    let auth = p.ready().await;

    let attacker = bus_connection(&bus.address).await;
    emit_action(&attacker, 1, "approve").await;
    emit_closed(&attacker, 1, 2).await;
    tokio::time::sleep(Duration::from_millis(200)).await;

    let (server, calls) = notification_server(&bus.address).await;
    tokio::time::sleep(Duration::from_millis(400)).await;

    let req = pending_permission(&p, &auth, &calls).await;
    let id = calls.lock().unwrap().notified[0].0;
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert_eq!(pending_count(p.addr(), &auth).await, 1);
    emit_action(&server, id, "approve").await;
    let (status, body) = tokio::time::timeout(Duration::from_secs(5), req)
        .await
        .expect("hook still waiting")
        .unwrap();
    assert_eq!(status, 200);
    assert_eq!(
        serde_json::from_str::<Value>(&body).unwrap(),
        json!({ "decision": "allow" })
    );
}
