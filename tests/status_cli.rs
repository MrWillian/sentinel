//! The real `sentinel status` process (P3 Status AC 1, 2).

mod common;

use common::*;
use sentinel::config::Paths;
use std::process::{Command, Output};
use std::time::{Duration, Instant};

/// HOME whose config points at `port`, with the test token.
fn status_home(tag: &str, port: u16) -> Paths {
    let paths = temp_paths(tag);
    std::fs::create_dir_all(&paths.config_dir).unwrap();
    std::fs::write(
        paths.config_file(),
        serde_json::json!({ "port": port }).to_string(),
    )
    .unwrap();
    std::fs::write(paths.token_file(), TOKEN).unwrap();
    paths
}

async fn run_status(paths: &Paths) -> Output {
    let home = paths.home.clone();
    tokio::task::spawn_blocking(move || {
        Command::new(env!("CARGO_BIN_EXE_sentinel"))
            .arg("status")
            .env_clear()
            .env("PATH", std::env::var("PATH").unwrap_or_default())
            .env("HOME", home)
            .output()
            .unwrap()
    })
    .await
    .unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn status_lists_sessions_and_pending_requests() {
    let d = Daemon::start("status", config(120)).await;
    let long: String = "x".repeat(300);
    let command = format!("echo {long}");
    let body = permission_json("s1-alpha", "/p/alpha", &command, false);
    let addr = d.addr;
    let pending = tokio::spawn(async move {
        let auth = format!("Bearer {TOKEN}");
        http(addr, "POST", "/v1/permission", Some(&auth), Some(&body)).await
    });
    d.wait_shown(1, Duration::from_secs(5)).await;
    let (code, _) = d
        .call(
            "POST",
            "/v1/event",
            Some(&stop_event_json("s2-beta", "/p/beta", "Pronto.")),
        )
        .await;
    assert_eq!(code, 202);
    let t = Instant::now();
    while d.state.lock().await.session("s2-beta").is_none() {
        assert!(t.elapsed() < Duration::from_secs(5));
        tokio::time::sleep(Duration::from_millis(5)).await;
    }

    let paths = status_home("status", d.addr.port());
    let out = run_status(&paths).await;
    assert_eq!(out.status.code(), Some(0));
    // The command, truncated to 200 chars: the first 199 + "…".
    let shown: String = command.chars().take(199).collect::<String>() + "…";
    let expected = format!(
        "alpha\n  diretório: /p/alpha\n  último evento: PermissionRequest\n  pendentes: 1\n  - Bash: {shown}\n\
         beta\n  diretório: /p/beta\n  último evento: Stop\n  pendentes: 0\n"
    );
    assert_eq!(String::from_utf8(out.stdout).unwrap(), expected);

    pending.abort();
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[tokio::test(flavor = "multi_thread")]
async fn status_prints_daemon_parado_and_exits_1() {
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let paths = status_home("parado", port);
    let out = run_status(&paths).await;
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(String::from_utf8(out.stdout).unwrap(), "daemon parado\n");
    let _ = std::fs::remove_dir_all(&paths.home);
}
