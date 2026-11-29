//! `POST /v1/requests/{id}/decision` (WID-13, WID-14, WID-16, WID-26, WID-27, WID-28).

mod common;

use common::*;
use sentinel::config::Paths;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::process::{Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};
use tokio::task::JoinHandle;

const PERMISSION: &str = include_str!("fixtures/permission_request.json");

struct HookRun {
    stdout: String,
}

fn hook_home(tag: &str, port: u16) -> Paths {
    let paths = temp_paths(tag);
    std::fs::create_dir_all(&paths.config_dir).unwrap();
    std::fs::write(
        paths.config_file(),
        json!({ "port": port, "timeout_secs": 120 }).to_string(),
    )
    .unwrap();
    std::fs::write(paths.token_file(), TOKEN).unwrap();
    paths
}

fn spawn_hook(paths: &Paths, stdin: &str) -> JoinHandle<HookRun> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_sentinel"))
        .arg("hook")
        .env_clear()
        .env("PATH", std::env::var("PATH").unwrap_or_default())
        .env("HOME", &paths.home)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stdin.as_bytes())
        .unwrap();
    tokio::task::spawn_blocking(move || {
        let status: ExitStatus = child.wait().unwrap();
        assert_eq!(status.code(), Some(0), "{status:?}");
        let mut stdout = String::new();
        child
            .stdout
            .take()
            .unwrap()
            .read_to_string(&mut stdout)
            .unwrap();
        HookRun { stdout }
    })
}

async fn stdout_of(tag: &str, action: &str, via_route: bool) -> (String, Vec<Value>) {
    let d = Daemon::start(tag, config(120)).await;
    let paths = hook_home(tag, d.addr.port());
    let hook = spawn_hook(&paths, PERMISSION);
    let shown = d.wait_shown(1, Duration::from_secs(5)).await;
    if via_route {
        let (_, raw) = d.call("GET", "/v1/sessions", None).await;
        let v: Value = serde_json::from_str(&raw).unwrap();
        let id = v["sessions"][0]["pending"][0]["id"].as_str().unwrap();
        let (status, body) = d
            .call(
                "POST",
                &format!("/v1/requests/{id}/decision"),
                Some(&json!({ "action": action }).to_string()),
            )
            .await;
        assert_eq!(status, 200, "{body}");
    } else {
        d.fake.click(shown[0].0, action);
    }
    let run = tokio::time::timeout(Duration::from_secs(5), hook)
        .await
        .unwrap_or_else(|_| panic!("hook still running"))
        .unwrap();
    let log = d.log_lines();
    let _ = std::fs::remove_dir_all(&paths.home);
    d.stop().await;
    (run.stdout, log)
}

#[tokio::test(flavor = "multi_thread")]
async fn hook_stdout_matches_the_notification_for_each_action() {
    for action in ["approve", "deny", "always"] {
        let (clicked, click_log) = stdout_of(&format!("click-{action}"), action, false).await;
        let (routed, log) = stdout_of(&format!("route-{action}"), action, true).await;
        assert_eq!(routed, clicked, "{action}");
        let clicked_line = click_log.last().unwrap();
        assert_eq!(clicked_line["source"], "notification", "{action}");
        assert!(
            clicked_line["latency_ms"].as_u64().is_some(),
            "{clicked_line}"
        );
        let line = log.last().unwrap();
        assert_eq!(line["source"], "widget", "{action}");
        assert!(line["latency_ms"].as_u64().is_some(), "{line}");
    }
}

fn ask(d: &Daemon, body: String) -> JoinHandle<(u16, String)> {
    let addr = d.addr;
    tokio::spawn(async move {
        let auth = format!("Bearer {TOKEN}");
        http(addr, "POST", "/v1/permission", Some(&auth), Some(&body)).await
    })
}

#[tokio::test(flavor = "multi_thread")]
async fn decision_route_rejects_bad_calls_and_a_second_decision() {
    let d = Daemon::start("decision-errors", config(30)).await;
    let pending = ask(&d, permission_json("s1", "/p/a", "ls", false));
    d.wait_shown(1, Duration::from_secs(2)).await;
    let (_, raw) = d.call("GET", "/v1/sessions", None).await;
    let v: Value = serde_json::from_str(&raw).unwrap();
    let id = v["sessions"][0]["pending"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(v["sessions"][0]["pending"][0]["can_always"], false);

    let (status, _) = http(
        d.addr,
        "POST",
        &format!("/v1/requests/{id}/decision"),
        None,
        Some(r#"{"action":"deny"}"#),
    )
    .await;
    assert_eq!(status, 401);

    let (status, _) = d
        .call(
            "POST",
            &format!("/v1/requests/{id}/decision"),
            Some(r#"{"action":"later"}"#),
        )
        .await;
    assert_eq!(status, 400);

    let (status, _) = d
        .call(
            "POST",
            &format!("/v1/requests/{id}/decision"),
            Some("not-json"),
        )
        .await;
    assert_eq!(status, 400);

    let (status, _) = d
        .call(
            "POST",
            "/v1/requests/r-999/decision",
            Some(r#"{"action":"deny"}"#),
        )
        .await;
    assert_eq!(status, 409);

    let (status, _) = d
        .call(
            "POST",
            &format!("/v1/requests/{id}/decision"),
            Some(r#"{"action":"always"}"#),
        )
        .await;
    assert_eq!(status, 409);

    let (_, still) = d.call("GET", "/v1/sessions", None).await;
    let still: Value = serde_json::from_str(&still).unwrap();
    assert_eq!(still["sessions"][0]["pending"].as_array().unwrap().len(), 1);

    let (status, _) = d
        .call(
            "POST",
            &format!("/v1/requests/{id}/decision"),
            Some(r#"{"action":"deny"}"#),
        )
        .await;
    assert_eq!(status, 200);
    let (status, _) = d
        .call(
            "POST",
            &format!("/v1/requests/{id}/decision"),
            Some(r#"{"action":"approve"}"#),
        )
        .await;
    assert_eq!(status, 409);

    let (status, body) = pending.await.unwrap();
    assert_eq!(status, 200);
    assert_eq!(
        serde_json::from_str::<Value>(&body).unwrap()["decision"],
        "deny"
    );
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn widget_decision_during_a_slow_notify_is_what_the_hook_gets() {
    let d = Daemon::start("slow-notify", config(1)).await;
    d.fake.set_delay(Duration::from_secs(5));
    let paths = hook_home("slow-notify-hook", d.addr.port());
    // The hook's read timeout follows the daemon timeout. One second is enough
    // for the decision, and shorter than the delayed show.
    std::fs::write(
        paths.config_file(),
        serde_json::json!({ "port": d.addr.port(), "timeout_secs": 1 }).to_string(),
    )
    .unwrap();
    let hook = spawn_hook(&paths, PERMISSION);
    let started = Instant::now();
    let id = loop {
        let (_, raw) = d.call("GET", "/v1/sessions", None).await;
        let v: Value = serde_json::from_str(&raw).unwrap();
        if let Some(id) = v["sessions"]
            .get(0)
            .and_then(|s| s["pending"].get(0))
            .and_then(|p| p["id"].as_str())
        {
            break id.to_string();
        }
        assert!(
            started.elapsed() < Duration::from_millis(500),
            "pending request did not appear before Notify"
        );
        tokio::time::sleep(Duration::from_millis(5)).await;
    };
    let (status, body) = d
        .call(
            "POST",
            &format!("/v1/requests/{id}/decision"),
            Some(r#"{"action":"approve"}"#),
        )
        .await;
    assert_eq!(status, 200, "{body}");
    let run = tokio::time::timeout(Duration::from_secs(3), hook)
        .await
        .unwrap_or_else(|_| panic!("hook still running"))
        .unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(run.stdout.trim()).unwrap()["hookSpecificOutput"]["decision"]
            ["behavior"],
        "allow"
    );
    let line = d.log_lines().last().cloned().unwrap();
    assert_eq!(line["source"], "widget");
    assert_eq!(line["decision"], "allow");
    assert!(line["latency_ms"].as_u64().is_some());
    let _ = std::fs::remove_dir_all(&paths.home);
    d.stop().await;
}
