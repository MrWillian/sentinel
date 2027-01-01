//! Grok Build imports `~/.claude/settings.json` and sends its native envelope
//! there. The Claude hook ignores it silently (no session labeled Claude, no
//! prompt blocked).

mod common;

use common::*;
use sentinel::agents::claude::is_foreign_payload;
use sentinel::config::Paths;
use sentinel::protocol::HookInput;
use serde_json::{json, Value};
use std::io::Write;
use std::net::TcpListener;
use std::process::{Command, Output, Stdio};

macro_rules! fixture {
    ($name:literal) => {
        include_str!(concat!("fixtures/agents/grok/2.0.25/", $name, ".json"))
    };
}

const FIXTURES: [(&str, &str); 5] = [
    ("UserPromptSubmit", fixture!("UserPromptSubmit")),
    ("Stop", fixture!("Stop")),
    ("StopFailure", fixture!("StopFailure")),
    ("StopCancelled", fixture!("StopCancelled")),
    ("Notification", fixture!("Notification")),
];

fn hook_home(tag: &str, port: u16) -> Paths {
    let paths = temp_paths(tag);
    std::fs::create_dir_all(&paths.config_dir).unwrap();
    std::fs::write(
        paths.config_file(),
        json!({ "port": port, "timeout_secs": 3 }).to_string(),
    )
    .unwrap();
    std::fs::write(paths.token_file(), TOKEN).unwrap();
    paths
}

fn feed(mut command: Command, home: &std::path::Path, stdin: &str) -> Output {
    let mut child = command
        .env_clear()
        .env("PATH", std::env::var("PATH").unwrap_or_default())
        .env("HOME", home)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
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

#[test]
fn claude_hook_ignores_grok_native_payloads_silently() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let paths = hook_home("grok-import", listener.local_addr().unwrap().port());
    let claude_hook = |payload: &str| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_sentinel"));
        command.arg("hook");
        feed(command, &paths.home, payload)
    };

    for (name, raw) in FIXTURES {
        let payload: Value = serde_json::from_str(raw).unwrap();
        assert!(payload.get("promptId").is_some(), "{name}: {payload}");
        assert!(
            payload.get("transcript_path").is_none(),
            "{name}: {payload}"
        );
        assert!(is_foreign_payload(&payload), "{name}: {payload}");
        let out = claude_hook(raw);
        assert_eq!(out.status.code(), Some(0), "{name}: {:?}", out.status);
        assert!(
            out.stdout.is_empty(),
            "{name}: hook printed {:?}",
            String::from_utf8_lossy(&out.stdout)
        );
        assert!(
            out.stderr.is_empty(),
            "{name}: hook wrote {:?}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
    let error = listener.accept().expect_err("the hook connected");
    assert_eq!(error.kind(), std::io::ErrorKind::WouldBlock);

    // Claude's own snake_case payload is not foreign.
    let claude = json!({
        "session_id": "s1",
        "cwd": "/tmp/p",
        "hook_event_name": "Stop",
    });
    assert!(!is_foreign_payload(&claude));

    // A tool event from Grok carries the same camelCase keys.
    let tool = json!({
        "hookEventName": "pre_tool_use",
        "hook_event_name": "PreToolUse",
        "sessionId": "s1",
        "cwd": "/tmp/p",
        "workspaceRoot": "/tmp/p",
        "toolName": "run_terminal_command",
        "toolInput": { "command": "ls" },
    });
    assert!(is_foreign_payload(&tool));
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn claude_stop_failure_snake_case_stays_on_the_claude_path() {
    let raw = include_str!("fixtures/stop_failure.json");
    let payload: Value = serde_json::from_str(raw).unwrap();
    assert_eq!(payload["hook_event_name"], "StopFailure");
    assert!(payload.get("promptId").is_none());
    assert!(!is_foreign_payload(&payload), "{payload}");
    let input: HookInput = serde_json::from_str(raw).unwrap();
    assert_eq!(input.session_id, "b8f2b6c0-7c1e-4d0d-9e43-3f4d4a6f8a01");
    assert_eq!(input.hook_event_name, "StopFailure");
    assert!(input.transcript_path.is_some());
}

const SESSION: &str = "0a1b2c3d-1111-4222-8333-444455556666";

fn event(session_id: &str, cwd: &str, hook_event: &str) -> Value {
    json!({
        "session_id": session_id,
        "cwd": cwd,
        "hook_event": hook_event,
        "agent": "grok",
    })
}

async fn post(d: &Daemon, body: &Value) {
    let (status, answer) = d.call("POST", "/v1/event", Some(&body.to_string())).await;
    assert_eq!(status, 202, "{answer}");
}

async fn sessions(d: &Daemon) -> Vec<Value> {
    let (status, body) = d.call("GET", "/v1/sessions", None).await;
    assert_eq!(status, 200, "{body}");
    let value: Value = serde_json::from_str(&body).unwrap();
    value["sessions"].as_array().unwrap().clone()
}

#[tokio::test(flavor = "multi_thread")]
async fn grok_never_waits_or_counts_amber() {
    let d = Daemon::start("grok-never-waits", config(3)).await;
    let ask = json!({
        "session_id": SESSION, "cwd": "/tmp/p", "hook_event": "PermissionRequest",
        "tool": "Bash", "input": { "command": "ls" }, "agent": "grok",
    });
    let mut notice = event(SESSION, "/tmp/p", "Notification");
    notice["notification_type"] = json!("permission_prompt");

    // Neither one creates a card.
    let (status, answer) = d
        .call("POST", "/v1/permission", Some(&ask.to_string()))
        .await;
    assert_eq!(status, 200, "{answer}");
    post(&d, &notice).await;
    assert_eq!(sessions(&d).await, Vec::<Value>::new());

    // Nor moves one that is running.
    post(&d, &event(SESSION, "/tmp/p", "UserPromptSubmit")).await;
    let (status, answer) = d
        .call("POST", "/v1/permission", Some(&ask.to_string()))
        .await;
    assert_eq!(status, 200, "{answer}");
    post(&d, &notice).await;
    let listed = sessions(&d).await;
    assert_eq!(listed.len(), 1, "{listed:?}");
    assert_eq!(listed[0]["state"], "rodando");
    assert_eq!(listed[0]["pending"], json!([]));
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn grok_card_is_observe_only() {
    let d = Daemon::start("grok-observe", config(3)).await;
    post(&d, &event(SESSION, "/tmp/p", "UserPromptSubmit")).await;
    let listed = sessions(&d).await;
    assert_eq!(listed[0]["id"], format!("grok:{SESSION}"));
    assert_eq!(listed[0]["agent"], "grok");
    assert_eq!(listed[0]["observe_only"], true);
    assert_eq!(
        listed[0]["observe_reason"],
        "o Sentinel só observa o Grok; a permissão é respondida no terminal"
    );
    assert_eq!(listed[0]["pending"], json!([]));
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn grok_duplicate_names_use_the_id_tail() {
    let d = Daemon::start("grok-names", config(3)).await;
    let first = "0a1b2c3d-1111-4222-8333-444455556666";
    let second = "0a1b2c3d-1111-4222-8333-44445555abcd";
    for id in [first, second] {
        post(&d, &event(id, "/tmp/proj", "UserPromptSubmit")).await;
    }
    let mut names: Vec<String> = sessions(&d)
        .await
        .iter()
        .map(|s| s["name"].as_str().unwrap().to_string())
        .collect();
    names.sort();
    assert_eq!(names, ["proj (6666)", "proj (abcd)"]);
    d.stop().await;
}

/// The same id from the Claude and the Grok is two sessions.
#[tokio::test(flavor = "multi_thread")]
async fn grok_and_claude_with_one_id_are_two_sessions() {
    let d = Daemon::start("grok-same-id", config(3)).await;
    post(&d, &event(SESSION, "/tmp/p", "UserPromptSubmit")).await;
    let mut claude = event(SESSION, "/tmp/p", "UserPromptSubmit");
    claude.as_object_mut().unwrap().remove("agent");
    post(&d, &claude).await;
    let mut ids: Vec<String> = sessions(&d)
        .await
        .iter()
        .map(|s| s["id"].as_str().unwrap().to_string())
        .collect();
    ids.sort();
    assert_eq!(ids, [SESSION.to_string(), format!("grok:{SESSION}")]);
    d.stop().await;
}
