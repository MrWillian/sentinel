//! The Cursor hook against a daemon: silent, always exit 0 (P2 Cursor AC 6 and 7).

mod common;

use common::*;
use sentinel::agent::Agent;
use sentinel::config::Paths;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

macro_rules! fixture {
    ($name:literal) => {
        include_str!(concat!(
            "fixtures/agents/cursor/2026.12.10-bbb5732/",
            $name,
            ".json"
        ))
    };
}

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

fn feed(mut command: Command, home: &Path, stdin: &str) -> Output {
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

async fn hook(paths: &Paths, args: &[&str], stdin: &str) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_sentinel"));
    command.arg("hook").args(args);
    let (home, stdin) = (paths.home.clone(), stdin.to_string());
    tokio::task::spawn_blocking(move || feed(command, &home, &stdin))
        .await
        .unwrap()
}

fn assert_silent_success(out: &Output, case: &str) {
    assert_eq!(out.status.code(), Some(0), "{case}: {:?}", out.status);
    assert!(
        out.stdout.is_empty(),
        "{case}: hook printed {:?}",
        String::from_utf8_lossy(&out.stdout)
    );
}

async fn get(d: &Daemon, path: &str) -> Value {
    let (status, body) = d.call("GET", path, None).await;
    assert_eq!(status, 200, "{body}");
    serde_json::from_str(&body).unwrap()
}

/// The hook gives up after its 80 ms budget, so under load the daemon may
/// still be handling the event when it exits.
async fn get_until(d: &Daemon, path: &str, ready: impl Fn(&Value) -> bool) -> Value {
    for _ in 0..500 {
        let value = get(d, path).await;
        if ready(&value) {
            return value;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    panic!("{path} never got there: {}", get(d, path).await);
}

const CURSOR: [&str; 2] = ["--agent", "cursor"];

#[tokio::test(flavor = "multi_thread")]
async fn cursor_hook_exits_zero_with_empty_stdout() {
    let d = Daemon::start("cursor-silent", config(3)).await;
    let paths = hook_home("cursor-silent-hook", d.addr.port());
    for (case, stdin) in [
        ("recognized", fixture!("beforeSubmitPrompt")),
        ("ignored", fixture!("sessionStart")),
        ("unrecognized", "not json"),
    ] {
        assert_silent_success(&hook(&paths, &CURSOR, stdin).await, case);
    }
    let some = |v: &Value| v["sessions"] != json!([]);
    let sessions = get_until(&d, "/v1/sessions", some).await;
    let sessions = sessions["sessions"].as_array().unwrap();
    assert_eq!(sessions.len(), 1, "{sessions:?}");
    assert_eq!(
        sessions[0]["id"],
        "cursor:82de43f6-e238-472b-87b1-b119402cd225"
    );
    d.stop().await;

    let closed = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let paths = hook_home("cursor-silent-down", closed);
    let out = hook(&paths, &CURSOR, fixture!("stop")).await;
    assert_silent_success(&out, "daemon down");
}

#[tokio::test(flavor = "multi_thread")]
async fn unrecognized_cursor_payload_exits_zero_and_flags_the_agent() {
    let d = Daemon::start("cursor-unrecognized", config(3)).await;
    let paths = hook_home("cursor-unrecognized-hook", d.addr.port());
    let new_shape = json!({ "conversationId": "c1", "hookEventName": "stop" }).to_string();
    assert_silent_success(&hook(&paths, &CURSOR, &new_shape).await, "new shape");
    let integrations = get_until(&d, "/v1/integrations", |v| *v != json!([])).await;
    let names: Vec<&str> = integrations
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["agent"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["cursor"]);
    assert_eq!(get(&d, "/v1/sessions").await["sessions"], json!([]));
    d.stop().await;
}

/// The body of the one `POST` the hook makes, read by a daemon stand-in.
/// The hook may give up before sending anything (it has an 80 ms budget); EOF
/// must fail the test instead of spinning forever, and every wait has a short
/// deadline so a starved runner fails instead of hanging the suite.
fn one_post(listener: TcpListener) -> std::thread::JoinHandle<Value> {
    const TIMEOUT: Duration = Duration::from_secs(5);
    listener.set_nonblocking(true).unwrap();
    std::thread::spawn(move || {
        let deadline = Instant::now() + TIMEOUT;
        let stream = loop {
            match listener.accept() {
                Ok((stream, _)) => break stream,
                Err(e) if e.kind() == ErrorKind::WouldBlock => {
                    assert!(Instant::now() < deadline, "the hook did not connect");
                    std::thread::sleep(Duration::from_millis(5));
                }
                Err(e) => panic!("accepting the hook connection: {e}"),
            }
        };
        stream.set_nonblocking(false).unwrap();
        let left = deadline.saturating_duration_since(Instant::now());
        assert!(!left.is_zero(), "the hook connected after the deadline");
        stream.set_read_timeout(Some(left)).unwrap();
        stream.set_write_timeout(Some(TIMEOUT)).unwrap();
        let mut reader = BufReader::new(stream);
        let mut length = 0;
        loop {
            let mut line = String::new();
            let read = reader
                .read_line(&mut line)
                .unwrap_or_else(|e| panic!("reading the request headers: {e}"));
            assert!(
                read > 0,
                "the hook closed the connection before the headers ended: {line:?}"
            );
            if line == "\r\n" {
                break;
            }
            if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                length = value.trim().parse().unwrap();
            }
        }
        let mut body = vec![0; length];
        reader
            .read_exact(&mut body)
            .unwrap_or_else(|e| panic!("reading the request body: {e}"));
        reader
            .get_mut()
            .write_all(b"HTTP/1.1 202 Accepted\r\ncontent-length: 0\r\n\r\n")
            .unwrap();
        serde_json::from_slice(&body).unwrap()
    })
}

/// The hook runs under a process whose `cmdline` is the Cursor agent's, inside
/// an Orca terminal.
#[test]
fn cursor_hook_sends_the_orca_origin() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let paths = hook_home("cursor-origin", listener.local_addr().unwrap().port());
    let version = paths.home.join("cursor-agent/versions/2026.12.10-bbb5732");
    std::fs::create_dir_all(&version).unwrap();
    let index = version.join("index.js");
    // Not `exec`: this shell has to stay as the hook's parent.
    std::fs::write(
        &index,
        format!(
            "echo $$ >&2\n\"{}\" hook --agent cursor\nexit $?\n",
            env!("CARGO_BIN_EXE_sentinel")
        ),
    )
    .unwrap();
    let posted = one_post(listener);
    let mut cursor = Command::new("env");
    cursor
        .args([
            "ORCA_WORKTREE_ID=repo::/tmp/p",
            "ORCA_PANE_KEY=tab:pane",
            "sh",
        ])
        .arg(&index);
    let out = feed(cursor, &paths.home, fixture!("beforeSubmitPrompt"));
    assert_silent_success(&out, "under cursor");
    let body = posted.join().unwrap();
    assert_eq!(body["agent"], "cursor");
    assert_eq!(body["hook_event"], "UserPromptSubmit");
    let shell: u64 = String::from_utf8_lossy(&out.stderr).trim().parse().unwrap();
    assert_eq!(body["agent_pid"], shell);
    assert!(body["agent_starttime"].as_u64().is_some(), "{body}");
    assert_eq!(
        body["origin"],
        json!({ "kind": "orca", "id": "repo::/tmp/p", "target": "tab:pane" })
    );
    let _ = std::fs::remove_dir_all(&paths.home);
}

/// Cursor runs the hooks of `~/.claude/settings.json` with its own payload. The
/// Claude hook posts nothing for it, whatever the event is called.
#[test]
fn claude_hook_ignores_the_cursor_payload() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let paths = hook_home("cursor-import", listener.local_addr().unwrap().port());
    let claude_hook = |payload: &str| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_sentinel"));
        command.arg("hook");
        feed(command, &paths.home, payload)
    };
    for imported in [
        fixture!("sessionStart"),
        fixture!("beforeSubmitPrompt"),
        fixture!("stop"),
    ] {
        // As recorded, and as if Cursor sent Claude's own event names.
        let mut renamed: Value = serde_json::from_str(imported).unwrap();
        renamed["hook_event_name"] = json!("Stop");
        renamed["cwd"] = json!("/tmp/p");
        for payload in [imported.to_string(), renamed.to_string()] {
            assert_silent_success(&claude_hook(&payload), &payload);
        }
    }
    let error = listener.accept().expect_err("the hook connected");
    assert_eq!(error.kind(), std::io::ErrorKind::WouldBlock);

    // The same body without `cursor_version` is Claude's, and is sent.
    listener.set_nonblocking(false).unwrap();
    let posted = one_post(listener);
    let own = json!({ "session_id": "s1", "cwd": "/tmp/p", "hook_event_name": "Stop" });
    assert_silent_success(&claude_hook(&own.to_string()), "claude");
    assert_eq!(posted.join().unwrap()["session_id"], "s1");
    let _ = std::fs::remove_dir_all(&paths.home);
}

const SESSION: &str = "cursor:82de43f6-e238-472b-87b1-b119402cd225";

/// The only listed Cursor session, once its state is `state`.
async fn card(d: &Daemon, state: &str) -> Value {
    let ready = |v: &Value| {
        v["sessions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s["id"] == SESSION && s["state"] == state)
    };
    let sessions = get_until(d, "/v1/sessions", ready).await;
    sessions["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == SESSION)
        .unwrap()
        .clone()
}

/// A daemon and the hook's home pointing at it.
async fn observed(tag: &str) -> (Daemon, Paths) {
    let d = Daemon::start(tag, config(3)).await;
    let paths = hook_home(&format!("{tag}-hook"), d.addr.port());
    (d, paths)
}

fn stop_with(status: &str) -> String {
    let mut payload: Value = serde_json::from_str(fixture!("stop")).unwrap();
    payload["status"] = json!(status);
    payload.to_string()
}

#[tokio::test(flavor = "multi_thread")]
async fn cursor_before_submit_prompt_marks_rodando_with_the_cursor_label() {
    let (d, paths) = observed("cursor-running").await;
    hook(&paths, &CURSOR, fixture!("beforeSubmitPrompt")).await;
    let session = card(&d, "rodando").await;
    assert_eq!(session["agent"], "cursor");
    assert_eq!(session["cwd"], "/tmp/p");
    assert_eq!(session["name"], "p");
    assert_eq!(Agent::Cursor.label(), "Cursor");
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn cursor_stop_is_terminou_for_every_status() {
    let (d, paths) = observed("cursor-stop").await;
    for status in ["completed", "aborted", "error"] {
        hook(&paths, &CURSOR, fixture!("beforeSubmitPrompt")).await;
        card(&d, "rodando").await;
        hook(&paths, &CURSOR, &end_of(status, status)).await;
        card(&d, "terminou").await;
    }
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn cursor_session_never_waits_or_asks() {
    let (d, paths) = observed("cursor-never-waits").await;
    hook(&paths, &CURSOR, fixture!("beforeSubmitPrompt")).await;
    card(&d, "rodando").await;
    for event in [
        "beforeShellExecution",
        "beforeMCPExecution",
        "preToolUse",
        "beforeReadFile",
        "subagentStart",
        "Notification",
        "PermissionRequest",
    ] {
        let mut payload: Value = serde_json::from_str(fixture!("stop")).unwrap();
        payload["hook_event_name"] = json!(event);
        assert_silent_success(&hook(&paths, &CURSOR, &payload.to_string()).await, event);
    }
    // Even a permission request sent straight to the daemon opens nothing.
    let ask = json!({
        "session_id": "82de43f6-e238-472b-87b1-b119402cd225", "cwd": "/tmp/p",
        "hook_event": "PermissionRequest", "tool": "Bash",
        "input": { "command": "ls" }, "agent": "cursor",
    });
    let (status, answer) = d
        .call("POST", "/v1/permission", Some(&ask.to_string()))
        .await;
    assert_eq!(status, 200, "{answer}");
    let session = card(&d, "rodando").await;
    assert_eq!(session["pending"], json!([]));
    // Nor does one for a session the daemon never saw create a card (AC 3).
    let mut unknown = ask.clone();
    unknown["session_id"] = json!("never-seen");
    let (status, answer) = d
        .call("POST", "/v1/permission", Some(&unknown.to_string()))
        .await;
    assert_eq!(status, 200, "{answer}");
    let (_, raw) = d.call("GET", "/v1/sessions", None).await;
    assert!(!raw.contains("never-seen"), "{raw}");
    assert!(!raw.contains("esperando"), "{raw}");
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn cursor_unknown_permission_and_notification_events_create_no_session() {
    let d = Daemon::start("cursor-observe-events", config(3)).await;
    for (n, event) in [
        json!({
            "session_id": "never-seen-permission",
            "cwd": "/tmp/p",
            "hook_event": "PermissionRequest",
            "tool": "Bash",
            "input": { "command": "ls" },
            "agent": "cursor",
        }),
        json!({
            "session_id": "never-seen-notification",
            "cwd": "/tmp/p",
            "hook_event": "Notification",
            "notification_type": "idle_prompt",
            "message": "oi",
            "agent": "cursor",
        }),
    ]
    .into_iter()
    .enumerate()
    {
        let (status, answer) = d.call("POST", "/v1/event", Some(&event.to_string())).await;
        assert_eq!(status, 202, "case {n}: {answer}");
    }
    let (_, raw) = d.call("GET", "/v1/sessions", None).await;
    assert!(!raw.contains("never-seen"), "{raw}");
    assert!(!raw.contains("esperando"), "{raw}");

    let prompt = json!({
        "session_id": "known",
        "cwd": "/tmp/p",
        "hook_event": "UserPromptSubmit",
        "agent": "cursor",
    });
    assert_eq!(
        d.call("POST", "/v1/event", Some(&prompt.to_string()))
            .await
            .0,
        202
    );
    let notice = json!({
        "session_id": "known",
        "cwd": "/tmp/p",
        "hook_event": "Notification",
        "notification_type": "idle_prompt",
        "message": "oi",
        "agent": "cursor",
    });
    assert_eq!(
        d.call("POST", "/v1/event", Some(&notice.to_string()))
            .await
            .0,
        202
    );
    let sessions = get(&d, "/v1/sessions").await;
    assert_eq!(sessions["sessions"][0]["state"], "rodando", "{sessions}");
    assert_eq!(sessions["sessions"][0]["pending"], json!([]), "{sessions}");
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn cursor_card_says_observe_only_with_the_reason() {
    let (d, paths) = observed("cursor-observe").await;
    hook(&paths, &CURSOR, fixture!("beforeSubmitPrompt")).await;
    let session = card(&d, "rodando").await;
    assert_eq!(session["observe_only"], true);
    assert_eq!(
        session["observe_reason"],
        "o Cursor não avisa o Sentinel quando pede permissão"
    );
    d.stop().await;
}

const SOON: std::time::Duration = std::time::Duration::from_secs(5);

/// The `stop` of Cursor has no text: the turn's end is announced with Claude's
/// line, and the next one replaces it like any `Terminou`.
#[tokio::test(flavor = "multi_thread")]
async fn cursor_stop_without_text_notifies_turno_encerrado() {
    let (d, paths) = observed("cursor-notifies").await;
    hook(&paths, &CURSOR, fixture!("beforeSubmitPrompt")).await;
    hook(&paths, &CURSOR, fixture!("stop")).await;
    let shown = d.wait_shown(1, SOON).await;
    let (first, spec) = &shown[0];
    assert_eq!(spec.title, "p");
    assert_eq!(spec.body, "Turno encerrado.");
    assert_eq!(spec.replaces_id, None);
    let session = card(&d, "terminou").await;
    assert!(session["snippet"].is_null(), "{session}");

    hook(&paths, &CURSOR, fixture!("beforeSubmitPrompt")).await;
    card(&d, "rodando").await;
    hook(&paths, &CURSOR, &end_of("turn-b", "error")).await;
    let shown = d.wait_shown(2, SOON).await;
    assert_eq!(shown[1].1.replaces_id, Some(*first));
    d.stop().await;
}

/// One line for the three agents: same text, a later end replaces it, and a
/// `NO_REPLY` reply stays silent.
#[tokio::test(flavor = "multi_thread")]
async fn every_agent_without_text_notifies_turno_encerrado() {
    for agent in Agent::ALL {
        let d = Daemon::start(&format!("no-text-{}", agent.wire()), config(3)).await;
        let stop = |text: Option<&str>| {
            json!({
                "session_id": "s1", "cwd": "/p/a", "hook_event": "Stop",
                "agent": agent.wire(), "last_assistant_message": text,
            })
            .to_string()
        };
        let send = |body: String| {
            let d = &d;
            async move {
                let (status, _) = d.call("POST", "/v1/event", Some(&body)).await;
                assert_eq!(status, 202);
            }
        };
        send(stop(None)).await;
        let shown = d.wait_shown(1, SOON).await;
        assert_eq!(shown[0].1.title, "a", "{agent:?}");
        assert_eq!(shown[0].1.body, "Turno encerrado.", "{agent:?}");

        send(stop(None)).await;
        let shown = d.wait_shown(2, SOON).await;
        assert_eq!(shown[1].1.replaces_id, Some(shown[0].0), "{agent:?}");

        send(stop(Some("NO_REPLY"))).await;
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
        assert_eq!(d.fake.shown().len(), 2, "{agent:?}: {:?}", d.fake.shown());
        d.stop().await;
    }
}

/// With no workspace root the session is still listed, with an empty `cwd` and
/// an empty name.
#[tokio::test(flavor = "multi_thread")]
async fn cursor_without_a_workspace_root_has_an_empty_cwd_and_name() {
    let (d, paths) = observed("cursor-no-root").await;
    for roots in [json!([]), Value::Null] {
        let mut payload: Value = serde_json::from_str(fixture!("beforeSubmitPrompt")).unwrap();
        payload["workspace_roots"] = roots;
        assert_silent_success(
            &hook(&paths, &CURSOR, &payload.to_string()).await,
            "no root",
        );
        let session = card(&d, "rodando").await;
        assert_eq!(session["cwd"], "");
        assert_eq!(session["name"], "");
    }
    d.stop().await;
}

/// Notifications shown, once any that was still on its way has arrived.
async fn settled(d: &Daemon, at_least: usize) -> usize {
    d.wait_shown(at_least, SOON).await;
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    d.fake.shown().len()
}

/// The fixture `stop` of the turn `turn`.
fn end_of(turn: &str, status: &str) -> String {
    let mut payload: Value = serde_json::from_str(&stop_with(status)).unwrap();
    payload["generation_id"] = json!(turn);
    payload.to_string()
}

/// A prompt queued behind a running turn: both ends are announced.
#[tokio::test(flavor = "multi_thread")]
async fn a_queued_prompt_notifies_both_ends() {
    let (d, paths) = observed("cursor-queued").await;
    for _ in 0..2 {
        hook(&paths, &CURSOR, fixture!("beforeSubmitPrompt")).await;
        card(&d, "rodando").await;
    }
    hook(&paths, &CURSOR, &end_of("turn-a", "completed")).await;
    d.wait_shown(1, SOON).await;
    hook(&paths, &CURSOR, &end_of("turn-b", "completed")).await;
    assert_eq!(settled(&d, 2).await, 2, "{:?}", d.fake.shown());
    d.stop().await;
}

/// The Cursor sends `aborted` and then `error` for one turn: one notification,
/// and the second one does not end the turn that started in between.
#[tokio::test(flavor = "multi_thread")]
async fn two_stops_of_one_cursor_turn_notify_once() {
    let (d, paths) = observed("cursor-one-end").await;
    hook(&paths, &CURSOR, fixture!("beforeSubmitPrompt")).await;
    card(&d, "rodando").await;
    hook(&paths, &CURSOR, &end_of("turn-a", "aborted")).await;
    card(&d, "terminou").await;
    hook(&paths, &CURSOR, &end_of("turn-a", "error")).await;
    assert_eq!(settled(&d, 1).await, 1, "{:?}", d.fake.shown());

    hook(&paths, &CURSOR, fixture!("beforeSubmitPrompt")).await;
    card(&d, "rodando").await;
    hook(&paths, &CURSOR, &end_of("turn-a", "error")).await;
    assert_eq!(settled(&d, 1).await, 1, "{:?}", d.fake.shown());
    card(&d, "rodando").await;
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn two_cursor_turns_notify_twice() {
    let (d, paths) = observed("cursor-two-turns").await;
    for turn in ["turn-a", "turn-b"] {
        hook(&paths, &CURSOR, fixture!("beforeSubmitPrompt")).await;
        card(&d, "rodando").await;
        hook(&paths, &CURSOR, &end_of(turn, "completed")).await;
        card(&d, "terminou").await;
    }
    assert_eq!(settled(&d, 2).await, 2, "{:?}", d.fake.shown());
    d.stop().await;
}

/// Better one notification too many than a lost end.
#[tokio::test(flavor = "multi_thread")]
async fn a_cursor_stop_without_generation_id_notifies() {
    let (d, paths) = observed("cursor-no-generation").await;
    let mut payload: Value = serde_json::from_str(fixture!("stop")).unwrap();
    payload.as_object_mut().unwrap().remove("generation_id");
    hook(&paths, &CURSOR, &payload.to_string()).await;
    assert_eq!(settled(&d, 1).await, 1, "{:?}", d.fake.shown());
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn cursor_observe_only_refuses_every_decision() {
    let d = Daemon::start("cursor-refuses", config(30)).await;
    let ask = json!({
        "session_id": "82de43f6-e238-472b-87b1-b119402cd225", "cwd": "/tmp/p",
        "hook_event": "PermissionRequest", "tool": "Bash",
        "input": { "command": "ls" }, "agent": "cursor",
    });
    let (status, _) = d
        .call("POST", "/v1/permission", Some(&ask.to_string()))
        .await;
    assert_eq!(status, 200);
    for (id, action) in [("r-1", "approve"), ("r-1", "deny"), ("r-1", "always")] {
        let body = json!({ "action": action }).to_string();
        let (status, _) = d
            .call("POST", &format!("/v1/requests/{id}/decision"), Some(&body))
            .await;
        assert_eq!(status, 409, "{action}");
    }
    let (_, raw) = d.call("GET", "/v1/sessions", None).await;
    assert!(!raw.contains("pending"), "{raw}");
    d.stop().await;
}
