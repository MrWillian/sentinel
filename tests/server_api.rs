//! Daemon HTTP surface: bind address, token check, health (P1 Daemon AC 1, 2, 11).

mod common;

use common::*;
use sentinel::config::Config;
use sentinel::daemon::server::bind;
use std::net::{IpAddr, Ipv4Addr};

#[tokio::test]
async fn bind_uses_loopback_and_configured_port() {
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let cfg = Config {
        port,
        ..Config::default()
    };
    let listener = bind(&cfg).await.unwrap();
    let addr = listener.local_addr().unwrap();
    assert_eq!(addr.ip(), IpAddr::V4(Ipv4Addr::LOCALHOST));
    assert_eq!(addr.port(), port);
}

#[tokio::test(flavor = "multi_thread")]
async fn requests_without_valid_token_get_401_and_no_side_effects() {
    let d = Daemon::start("noauth", config(30)).await;
    let perm = permission_json("s1", "/p/alpha", "rm -rf build", true);
    let event = stop_event_json("s2", "/p/beta", "done");
    let routes: [(&str, &str, Option<&str>); 5] = [
        ("GET", "/v1/health", None),
        ("GET", "/v1/sessions", None),
        ("POST", "/v1/permission", Some(&perm)),
        ("POST", "/v1/event", Some(&event)),
        ("GET", "/v1/unknown", None),
    ];
    let wrong = format!("Bearer {}", "f".repeat(64));
    let basic = format!("Basic {TOKEN}");
    let bare = TOKEN.to_string();
    let auths: [Option<&str>; 5] = [
        None,
        Some(&wrong),
        Some(&basic),
        Some(&bare),
        Some("Bearer "),
    ];
    for (method, path, body) in routes {
        for auth in auths {
            let (status, _) = http(d.addr, method, path, auth, body).await;
            assert_eq!(status, 401, "{method} {path} with {auth:?}");
        }
    }
    // Give a background notification task the chance to run, if one had been started.
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;

    // No notification, no session, no pending request, no log line.
    assert!(d.fake.shown().is_empty());
    let (status, body) = d.call("GET", "/v1/sessions", None).await;
    assert_eq!(status, 200);
    let v: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(v["sessions"], serde_json::json!([]));
    assert!(d.log_lines().is_empty());
}

#[tokio::test]
async fn health_returns_200_with_token() {
    let d = Daemon::start("health", config(30)).await;
    let (status, _) = d.call("GET", "/v1/health", None).await;
    assert_eq!(status, 200);
    d.stop().await;
}

struct CliEnv(Option<std::ffi::OsString>);

impl Drop for CliEnv {
    fn drop(&mut self) {
        match self.0.take() {
            Some(value) => unsafe { std::env::set_var("ORCA_CLI_COMMAND", value) },
            None => unsafe { std::env::remove_var("ORCA_CLI_COMMAND") },
        }
    }
}

fn wait_for_file(path: &std::path::Path) -> Option<String> {
    let started = std::time::Instant::now();
    while started.elapsed() < std::time::Duration::from_secs(5) {
        if let Ok(text) = std::fs::read_to_string(path) {
            if !text.is_empty() {
                return Some(text);
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    None
}

#[tokio::test(flavor = "multi_thread")]
async fn a_later_event_with_origin_makes_open_follow_the_orca_rule() {
    use std::os::unix::fs::PermissionsExt;
    let bin = std::env::temp_dir().join(format!("sentinel-server-origin-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&bin);
    std::fs::create_dir_all(&bin).unwrap();
    let cli = bin.join("orca");
    std::fs::write(
        &cli,
        "#!/bin/sh\n\
         printf 'arg:%s\\n' \"$@\" >> \"$(dirname \"$0\")/calls.log\"\n\
         case \"$1 $2\" in\n\
         'worktree show') printf '%s' '{\"ok\":true,\"result\":{\"worktree\":{\"isArchived\":false}}}' ;;\n\
         'worktree activate') printf '%s' \"$4\" > \"$(dirname \"$0\")/activated\"; printf '%s' '{\"ok\":true,\"result\":{\"activated\":true}}' ;;\n\
         'worktree ps') printf '%s' '{\"ok\":true,\"result\":{\"worktrees\":[]}}' ;;\n\
         *) exit 1 ;;\n\
         esac\n",
    )
    .unwrap();
    std::fs::set_permissions(&cli, std::fs::Permissions::from_mode(0o755)).unwrap();
    let _env = CliEnv(std::env::var_os("ORCA_CLI_COMMAND"));
    unsafe { std::env::set_var("ORCA_CLI_COMMAND", &cli) };

    let d = Daemon::start("server-open-origin", config(30)).await;
    let cwd = bin.join("worktree");
    std::fs::create_dir_all(&cwd).unwrap();
    let first = serde_json::json!({
        "session_id": "s1",
        "cwd": cwd.to_string_lossy(),
        "hook_event": "UserPromptSubmit",
    })
    .to_string();
    assert_eq!(d.call("POST", "/v1/event", Some(&first)).await.0, 202);
    let later = serde_json::json!({
        "session_id": "s1",
        "cwd": cwd.to_string_lossy(),
        "hook_event": "UserPromptSubmit",
        "claude_pid": 123,
        "origin": {"kind": "orca", "id": "repo::/later", "target": "1:2"},
    })
    .to_string();
    assert_eq!(d.call("POST", "/v1/event", Some(&later)).await.0, 202);
    assert!(d.state.lock().await.origin_of("s1").is_some());

    let (status, _) = d.call("POST", "/v1/sessions/s1/open", None).await;
    assert_eq!(status, 202);
    assert_eq!(
        wait_for_file(&bin.join("activated")).as_deref(),
        Some("id:repo::/later"),
        "calls: {:?}",
        std::fs::read_to_string(bin.join("calls.log")).unwrap_or_default()
    );
    let calls = std::fs::read_to_string(bin.join("calls.log")).unwrap_or_default();
    assert!(calls.lines().any(|l| l == "arg:show"), "{calls}");
    assert!(calls.lines().any(|l| l == "arg:activate"), "{calls}");
    assert!(!calls.lines().any(|l| l == "arg:ps"), "{calls}");
    d.stop().await;
    let _ = std::fs::remove_dir_all(&bin);
}
