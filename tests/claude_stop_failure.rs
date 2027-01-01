//! Claude Code's real `StopFailure` payload ends the turn as `Terminou`
//! (AD-074): adapter, hook, daemon and installer.

mod common;

use common::*;
use sentinel::config::Paths;
use sentinel::hook::translate::event_body;
use sentinel::installer::settings;
use sentinel::protocol::HookInput;
use serde_json::{json, Value};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const STOP_FAILURE: &str = include_str!("fixtures/agents/claude/2.1.358/StopFailure.json");
const ERROR_TEXT: &str = "API Error: Request rejected (429) · Rate limit reached for test";

fn hook_home(tag: &str, port: u16) -> Paths {
    let paths = temp_paths(tag);
    std::fs::create_dir_all(&paths.config_dir).unwrap();
    std::fs::write(
        paths.config_file(),
        json!({ "port": port, "timeout_secs": 30 }).to_string(),
    )
    .unwrap();
    std::fs::write(paths.token_file(), TOKEN).unwrap();
    paths
}

fn run_hook(paths: &Paths, stdin: &str) -> std::process::Output {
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
    child.wait_with_output().unwrap()
}

async fn sessions(d: &Daemon) -> Vec<Value> {
    let (status, raw) = d.call("GET", "/v1/sessions", None).await;
    assert_eq!(status, 200);
    let value: Value = serde_json::from_str(&raw).unwrap();
    value["sessions"].as_array().unwrap().clone()
}

#[test]
fn real_claude_stop_failure_payload_maps_to_stop_failure_event() {
    let payload: Value = serde_json::from_str(STOP_FAILURE).unwrap();
    assert!(!sentinel::agents::claude::is_foreign_payload(&payload));
    let input: HookInput = serde_json::from_str(STOP_FAILURE).unwrap();
    assert_eq!(input.session_id, "b8f2b6c0-7c1e-4d0d-9e43-3f4d4a6f8a01");
    assert_eq!(input.cwd, "/home/user/demo");
    assert_eq!(input.hook_event_name, "StopFailure");
    assert_eq!(input.last_assistant_message.as_deref(), Some(ERROR_TEXT));
    assert!(input.transcript_path.is_some());
    assert_eq!(input.message, None);
    assert_eq!(input.notification_type, None);

    let body = event_body(&input, Some(42), Some(4242));
    assert_eq!(body.session_id, input.session_id);
    assert_eq!(body.cwd, input.cwd);
    assert_eq!(body.hook_event, "StopFailure");
    assert_eq!(body.last_assistant_message.as_deref(), Some(ERROR_TEXT));
    assert_eq!(body.message, None);
    assert_eq!(body.notification_type, None);
    assert_eq!(body.transcript_path, input.transcript_path);
    assert_eq!(body.claude_pid, Some(42));
    assert_eq!(body.claude_starttime, Some(4242));
}

#[tokio::test(flavor = "multi_thread")]
async fn stop_failure_event_ends_the_turn_as_terminou_and_notifies() {
    let d = Daemon::start("stop-failure-event", config(30)).await;
    let input: HookInput = serde_json::from_str(STOP_FAILURE).unwrap();
    let prompt = json!({
        "session_id": input.session_id,
        "cwd": input.cwd,
        "hook_event": "UserPromptSubmit",
    })
    .to_string();
    assert_eq!(d.call("POST", "/v1/event", Some(&prompt)).await.0, 202);
    assert_eq!(sessions(&d).await[0]["state"], "rodando");

    let body = serde_json::to_string(&event_body(&input, None, None)).unwrap();
    assert_eq!(d.call("POST", "/v1/event", Some(&body)).await.0, 202);

    let list = sessions(&d).await;
    assert_eq!(list.len(), 1);
    assert_eq!(list[0]["state"], "terminou");
    assert_eq!(list[0]["last_event"], "StopFailure");
    assert_eq!(list[0]["snippet"], ERROR_TEXT);

    let shown = d.wait_shown(1, Duration::from_secs(2)).await;
    assert_eq!(shown[0].1.title, "demo");
    assert_eq!(shown[0].1.body, ERROR_TEXT);
    let labels: Vec<&str> = shown[0]
        .1
        .actions
        .iter()
        .map(|(_, label)| label.as_str())
        .collect();
    assert_eq!(labels, ["Abrir sessão", "Dispensar"]);

    let (status, raw) = d.call("GET", "/v1/integrations", None).await;
    assert_eq!(status, 200);
    assert_eq!(raw, "[]");
    assert_eq!(d.log_lines().last().unwrap()["event"], "StopFailure");
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn stop_failure_without_message_notifies_turno_encerrado_without_transcript() {
    let d = Daemon::start("stop-failure-no-message", config(30)).await;
    std::fs::create_dir_all(&d.paths.home).unwrap();
    let transcript = d.paths.home.join("session.jsonl");
    let previous = json!({
        "type": "assistant",
        "message": {
            "role": "assistant",
            "content": [{ "type": "text", "text": "resposta normal anterior" }]
        }
    });
    std::fs::write(&transcript, format!("{previous}\n")).unwrap();

    let input: HookInput = serde_json::from_str(STOP_FAILURE).unwrap();
    let prompt = json!({
        "session_id": input.session_id,
        "cwd": input.cwd,
        "hook_event": "UserPromptSubmit",
    })
    .to_string();
    assert_eq!(d.call("POST", "/v1/event", Some(&prompt)).await.0, 202);

    let mut body = event_body(&input, None, None);
    body.last_assistant_message = None;
    body.transcript_path = Some(transcript.to_string_lossy().into_owned());
    let raw = serde_json::to_string(&body).unwrap();
    assert_eq!(d.call("POST", "/v1/event", Some(&raw)).await.0, 202);

    let list = sessions(&d).await;
    assert_eq!(list.len(), 1);
    assert_eq!(list[0]["state"], "terminou");
    assert_eq!(list[0]["last_event"], "StopFailure");
    assert!(list[0]["snippet"].is_null(), "{list:?}");

    let shown = d.wait_shown(1, Duration::from_secs(2)).await;
    assert_eq!(shown[0].1.title, "demo");
    assert_eq!(shown[0].1.body, "Turno encerrado.");
    assert!(!shown[0].1.body.contains("resposta normal anterior"));

    let (_, integrations) = d.call("GET", "/v1/integrations", None).await;
    assert_eq!(integrations, "[]");
    assert_eq!(d.log_lines().last().unwrap()["event"], "StopFailure");
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn claude_hook_forwards_a_real_stop_failure_to_the_daemon() {
    let d = Daemon::start("stop-failure-hook", config(30)).await;
    let paths = hook_home("stop-failure-hook", d.addr.port());
    let run = tokio::task::spawn_blocking({
        let paths = paths.clone();
        move || run_hook(&paths, STOP_FAILURE)
    })
    .await
    .unwrap();
    assert_eq!(run.status.code(), Some(0));
    assert!(run.stdout.is_empty());

    let t = Instant::now();
    loop {
        let list = sessions(&d).await;
        if list.len() == 1 && list[0]["state"] == "terminou" {
            assert_eq!(list[0]["last_event"], "StopFailure");
            assert_eq!(list[0]["snippet"], ERROR_TEXT);
            break;
        }
        assert!(t.elapsed() < Duration::from_secs(2), "{list:?}");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let shown = d.wait_shown(1, Duration::from_secs(2)).await;
    assert_eq!(shown[0].1.body, ERROR_TEXT);
    let (_, raw) = d.call("GET", "/v1/integrations", None).await;
    assert_eq!(raw, "[]");
    let _ = std::fs::remove_dir_all(&paths.home);
    d.stop().await;
}

#[test]
fn installer_adds_and_removes_the_stop_failure_hook() {
    assert!(settings::EVENTS.contains(&"StopFailure"));
    let before = json!({ "model": "opus" });
    let installed = settings::add_hooks(before.clone(), Path::new("/opt/sentinel"), 120);
    assert_eq!(
        installed["hooks"]["StopFailure"],
        json!([{ "hooks": [{
            "type": "command",
            "command": "\"/opt/sentinel\" hook"
        }] }])
    );
    assert_eq!(settings::remove_hooks(installed), before);
}
