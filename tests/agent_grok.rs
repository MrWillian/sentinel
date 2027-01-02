//! Grok Build imports `~/.claude/settings.json` and sends its native envelope
//! there. The Claude hook ignores it silently (no session labeled Claude, no
//! prompt blocked).

mod common;

use common::*;
use sentinel::agents::claude::is_foreign_payload;
use sentinel::agents::grok::translate;
use sentinel::agents::Translated;
use sentinel::config::Paths;
use sentinel::protocol::HookInput;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::net::TcpListener;
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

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

macro_rules! native {
    ($name:literal) => {
        include_str!(concat!("fixtures/agents/grok/2.0.31/", $name, ".json"))
    };
}

const GROK: [&str; 2] = ["--agent", "grok"];
const SOON: Duration = Duration::from_secs(5);

/// The session of the 2.0.31 turn fixtures.
const NATIVE: &str = "grok:c08cd570-bb02-4e96-ae0b-a0d45d796575";

/// Runs `sentinel hook` with `args` and the extra environment `env`.
async fn hook(paths: &Paths, args: &[&str], env: &[(&str, &str)], stdin: &str) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_sentinel"));
    command.arg("hook").args(args);
    let env: Vec<(String, String)> = env
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    let (home, stdin) = (paths.home.clone(), stdin.to_string());
    tokio::task::spawn_blocking(move || {
        // `feed` clears the environment, so the extras go in through `env`.
        let mut wrapper = Command::new("env");
        for (key, value) in &env {
            wrapper.arg(format!("{key}={value}"));
        }
        wrapper.arg(command.get_program()).args(command.get_args());
        feed(wrapper, &home, &stdin)
    })
    .await
    .unwrap()
}

fn assert_silent_success(out: &Output, case: &str) {
    assert_eq!(out.status.code(), Some(0), "{case}: {:?}", out.status);
    for (stream, bytes) in [("stdout", &out.stdout), ("stderr", &out.stderr)] {
        assert!(
            bytes.is_empty(),
            "{case}: hook wrote to {stream}: {:?}",
            String::from_utf8_lossy(bytes)
        );
    }
}

/// The hook gives up after its 80 ms budget, so under load the daemon may still
/// be handling the event when it exits.
async fn get_until(d: &Daemon, path: &str, ready: impl Fn(&Value) -> bool) -> Value {
    let mut last = Value::Null;
    for _ in 0..500 {
        let (status, body) = d.call("GET", path, None).await;
        assert_eq!(status, 200, "{body}");
        last = serde_json::from_str(&body).unwrap();
        if ready(&last) {
            return last;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("{path} never got there: {last}");
}

async fn card(d: &Daemon, state: &str) -> Value {
    let sessions = get_until(d, "/v1/sessions", |v| {
        v["sessions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s["id"] == NATIVE && s["state"] == state)
    })
    .await;
    sessions["sessions"][0].clone()
}

async fn observed(tag: &str) -> (Daemon, Paths) {
    let d = Daemon::start(tag, config(3)).await;
    let paths = hook_home(&format!("{tag}-hook"), d.addr.port());
    (d, paths)
}

#[tokio::test(flavor = "multi_thread")]
async fn grok_fixtures_go_from_running_to_done() {
    let (d, paths) = observed("grok-turn").await;
    for (case, prompt, end) in [
        ("stop", native!("UserPromptSubmit"), native!("Stop")),
        (
            "failure",
            native!("UserPromptSubmit"),
            native!("StopFailure"),
        ),
    ] {
        // Each case is a turn of its own.
        let (prompt, end) = (of_turn(prompt, case), of_turn(end, case));
        assert_silent_success(&hook(&paths, &GROK, &[], &prompt.to_string()).await, case);
        let running = card(&d, "rodando").await;
        assert_eq!(running["agent"], "grok", "{case}");
        assert_eq!(running["cwd"], "/tmp/p", "{case}");
        assert_silent_success(&hook(&paths, &GROK, &[], &end.to_string()).await, case);
        card(&d, "terminou").await;
    }
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn grok_summary_is_clean() {
    let (d, paths) = observed("grok-summary").await;
    let mut end: Value = serde_json::from_str(native!("Stop")).unwrap();
    end["lastAssistantMessage"] = json!("linha 1\n\nlinha 2\r\n\t fim");
    hook(&paths, &GROK, &[], &end.to_string()).await;
    let session = card(&d, "terminou").await;
    assert_eq!(session["snippet"], "linha 1 linha 2 fim");
    let shown = d.wait_shown(1, SOON).await;
    assert_eq!(shown.len(), 1);

    // A silent reply leaves no summary and no notification (AD-047).
    end["promptId"] = json!("silent-turn");
    end["lastAssistantMessage"] = json!("NO_REPLY");
    hook(&paths, &GROK, &[], &end.to_string()).await;
    get_until(&d, "/v1/sessions", |v| {
        v["sessions"][0]["snippet"].is_null()
    })
    .await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(d.fake.shown().len(), 1, "{:?}", d.fake.shown());
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn grok_end_without_text_notifies_turn_ended() {
    let (d, paths) = observed("grok-no-text").await;
    hook(&paths, &GROK, &[], native!("StopCancelled")).await;
    let session = card(&d, "terminou").await;
    assert!(session["snippet"].is_null(), "{session}");
    let shown = d.wait_shown(1, SOON).await;
    assert_eq!(shown[0].1.body, "Turno encerrado.");
    d.stop().await;
}

/// The body of the one `POST` the hook makes, read by a daemon stand-in.
fn one_post(listener: TcpListener) -> std::thread::JoinHandle<String> {
    listener.set_nonblocking(true).unwrap();
    std::thread::spawn(move || {
        let deadline = Instant::now() + SOON;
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
        stream.set_read_timeout(Some(SOON)).unwrap();
        let mut reader = BufReader::new(stream);
        let mut length = 0;
        loop {
            let mut line = String::new();
            let read = reader.read_line(&mut line).unwrap();
            assert!(read > 0, "closed before the headers ended");
            if line == "\r\n" {
                break;
            }
            if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                length = value.trim().parse().unwrap();
            }
        }
        let mut body = vec![0; length];
        reader.read_exact(&mut body).unwrap();
        reader
            .get_mut()
            .write_all(b"HTTP/1.1 202 Accepted\r\ncontent-length: 0\r\n\r\n")
            .unwrap();
        String::from_utf8(body).unwrap()
    })
}

#[tokio::test(flavor = "multi_thread")]
async fn grok_body_carries_no_prompt_or_transcript() {
    // The second prompt of a session is the one that names the transcript.
    let sequence: Value = serde_json::from_str(native!("sequence-send-now")).unwrap();
    let prompt = &sequence[1];
    assert!(prompt["transcriptPath"].is_string());
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let paths = hook_home("grok-body", listener.local_addr().unwrap().port());
    let posted = one_post(listener);
    assert_silent_success(
        &hook(&paths, &GROK, &[], &prompt.to_string()).await,
        "prompt",
    );
    let raw = posted.join().unwrap();
    for secret in [
        prompt["prompt"].as_str().unwrap(),
        "transcripts",
        ".jsonl",
        "permissionMode",
        "timestamp",
    ] {
        assert!(!raw.contains(secret), "{secret}: {raw}");
    }
    let body: Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(body["transcript_path"], Value::Null);
    assert_eq!(body["message"], Value::Null);
    assert_eq!(body["generation_id"], prompt["promptId"]);
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[tokio::test(flavor = "multi_thread")]
async fn grok_hook_is_silent_and_succeeds() {
    let (d, paths) = observed("grok-silent").await;
    let cases = [
        ("recognized", native!("UserPromptSubmit")),
        ("ignored", native!("StopShutdown")),
        ("unreadable", "not json"),
        ("empty", ""),
    ];
    for (case, stdin) in cases {
        assert_silent_success(&hook(&paths, &GROK, &[], stdin).await, case);
    }
    // As the installed command runs it, inside Grok's hook environment.
    let env = [("GROK_HOOK_EVENT", "stop")];
    assert_silent_success(&hook(&paths, &GROK, &env, native!("Stop")).await, "env");
    card(&d, "terminou").await;
    d.stop().await;

    let closed = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let paths = hook_home("grok-silent-down", closed);
    for (case, stdin) in cases {
        assert_silent_success(&hook(&paths, &GROK, &[], stdin).await, case);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn grok_unknown_shape_is_an_integration_notice() {
    let stop: Value = serde_json::from_str(native!("Stop")).unwrap();
    for field in ["sessionId", "hookEventName", "reason"] {
        let (d, paths) = observed("grok-unknown").await;
        let mut payload = stop.clone();
        payload.as_object_mut().unwrap().remove(field);
        assert_silent_success(&hook(&paths, &GROK, &[], &payload.to_string()).await, field);
        let notes = get_until(&d, "/v1/integrations", |v| *v != json!([])).await;
        assert_eq!(notes.as_array().unwrap().len(), 1, "{field}: {notes}");
        assert_eq!(notes[0]["agent"], "grok", "{field}");
        let (_, sessions) = d.call("GET", "/v1/sessions", None).await;
        let sessions: Value = serde_json::from_str(&sessions).unwrap();
        assert_eq!(sessions["sessions"], json!([]), "{field}");
        d.stop().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn cursor_hook_is_silent_inside_grok() {
    // What Grok sends to a `~/.cursor/hooks.json` entry it imports.
    let imported = native!("CursorEntryStop");
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let paths = hook_home("grok-cursor", listener.local_addr().unwrap().port());
    let env = [("GROK_HOOK_EVENT", "stop")];
    let out = hook(&paths, &["--agent", "cursor"], &env, imported).await;
    assert_silent_success(&out, "inside grok");
    let error = listener.accept().expect_err("the hook connected");
    assert_eq!(error.kind(), ErrorKind::WouldBlock);
    let _ = std::fs::remove_dir_all(&paths.home);

    // Without the variable the same payload is the Cursor's, and is sent.
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let paths = hook_home("grok-cursor-own", listener.local_addr().unwrap().port());
    let posted = one_post(listener);
    let out = hook(&paths, &["--agent", "cursor"], &[], imported).await;
    assert_silent_success(&out, "outside grok");
    let body: Value = serde_json::from_str(&posted.join().unwrap()).unwrap();
    assert_eq!(body["agent"], "cursor");
    let _ = std::fs::remove_dir_all(&paths.home);
}

/// The 2.0.31 envelope, which may name a transcript, is still not Claude's.
#[test]
fn claude_hook_ignores_grok_2_0_31_payloads_silently() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let paths = hook_home("grok-import-new", listener.local_addr().unwrap().port());
    let sequence: Value = serde_json::from_str(native!("sequence-send-now")).unwrap();
    let mut payloads = sequence.as_array().unwrap().clone();
    for raw in [
        native!("UserPromptSubmit"),
        native!("Stop"),
        native!("StopFailure"),
        native!("StopCancelled"),
        native!("StopShutdown"),
        native!("Notification"),
    ] {
        payloads.push(serde_json::from_str(raw).unwrap());
    }
    for payload in payloads {
        assert!(is_foreign_payload(&payload), "{payload}");
        let mut command = Command::new(env!("CARGO_BIN_EXE_sentinel"));
        command.arg("hook");
        let out = feed(command, &paths.home, &payload.to_string());
        assert_silent_success(&out, "claude hook");
    }
    let error = listener.accept().expect_err("the hook connected");
    assert_eq!(error.kind(), ErrorKind::WouldBlock);
    let _ = std::fs::remove_dir_all(&paths.home);
}

/// Sends what the hook would send for `payload`, without its time budget.
async fn report(d: &Daemon, payload: &Value) {
    let Translated::Event(body) = translate(payload) else {
        panic!("not an event: {payload}");
    };
    post(d, &serde_json::to_value(body).unwrap()).await;
}

fn payload(raw: &str) -> Value {
    serde_json::from_str(raw).unwrap()
}

/// The fixture `name` as the turn `turn`.
fn of_turn(raw: &str, turn: &str) -> Value {
    let mut value = payload(raw);
    value["promptId"] = json!(turn);
    value
}

async fn state_of_native(d: &Daemon) -> String {
    sessions(d).await[0]["state"].as_str().unwrap().to_string()
}

/// Notifications shown, once any that was still on its way has arrived.
async fn settled(d: &Daemon, at_least: usize) -> usize {
    d.wait_shown(at_least, SOON).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    d.fake.shown().len()
}

#[tokio::test(flavor = "multi_thread")]
async fn grok_repeated_end_is_ignored() {
    let d = Daemon::start("grok-repeated", config(3)).await;
    report(&d, &of_turn(native!("UserPromptSubmit"), "turn-a")).await;
    report(&d, &of_turn(native!("Stop"), "turn-a")).await;
    assert_eq!(settled(&d, 1).await, 1);
    // A `StopCancelled` after the `Stop` of the same turn.
    report(&d, &of_turn(native!("StopCancelled"), "turn-a")).await;
    assert_eq!(settled(&d, 1).await, 1, "{:?}", d.fake.shown());
    assert_eq!(state_of_native(&d).await, "terminou");
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn grok_end_without_prompt_id_notifies() {
    let d = Daemon::start("grok-no-id", config(3)).await;
    let mut end = payload(native!("Stop"));
    end.as_object_mut().unwrap().remove("promptId");
    for n in 1..=2 {
        report(&d, &end).await;
        assert_eq!(settled(&d, n).await, n, "{:?}", d.fake.shown());
    }
    assert_eq!(state_of_native(&d).await, "terminou");
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn grok_ended_turns_are_bounded() {
    let d = Daemon::start("grok-bounded", config(3)).await;
    for n in 0..12 {
        report(&d, &of_turn(native!("Stop"), &format!("turn-{n}"))).await;
    }
    let state = d.state.lock().await;
    let session = state.session(NATIVE).unwrap();
    let kept: Vec<&str> = session.ended_turns.iter().map(String::as_str).collect();
    let newest: Vec<String> = (4..12).map(|n| format!("turn-{n}")).collect();
    assert_eq!(kept, newest);
    drop(state);
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn grok_late_end_of_a_replaced_turn_keeps_running() {
    let d = Daemon::start("grok-late", config(3)).await;
    // The four reports of a cancel and a next prompt, with the end of the
    // cancelled turn arriving after the next prompt.
    let turns = payload(native!("sequence-cancel-then-next"));
    let [first, cancelled, next, done] = &turns.as_array().unwrap()[..] else {
        panic!("{turns}");
    };
    report(&d, first).await;
    report(&d, next).await;
    report(&d, cancelled).await;
    assert_eq!(state_of_native(&d).await, "rodando");
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(d.fake.shown().len(), 0, "{:?}", d.fake.shown());

    report(&d, done).await;
    assert_eq!(state_of_native(&d).await, "terminou");
    assert_eq!(settled(&d, 1).await, 1, "{:?}", d.fake.shown());
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn grok_send_now_replaces_the_open_turn() {
    let d = Daemon::start("grok-send-now", config(3)).await;
    let turns = payload(native!("sequence-send-now"));
    let [first, second, done] = &turns.as_array().unwrap()[..] else {
        panic!("{turns}");
    };
    let session = format!("grok:{}", first["sessionId"].as_str().unwrap());
    let replaced = first["promptId"].as_str().unwrap();
    report(&d, first).await;
    assert!(!d.state.lock().await.turn_ended(&session, replaced));
    report(&d, second).await;
    assert!(d.state.lock().await.turn_ended(&session, replaced));
    assert_eq!(state_of_native(&d).await, "rodando");

    report(&d, done).await;
    assert_eq!(state_of_native(&d).await, "terminou");
    assert_eq!(settled(&d, 1).await, 1, "{:?}", d.fake.shown());
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn grok_prompt_of_an_ended_turn_is_ignored() {
    let d = Daemon::start("grok-ended-prompt", config(3)).await;
    // The end of the turn overtakes its own prompt.
    report(&d, &of_turn(native!("Stop"), "turn-a")).await;
    report(&d, &of_turn(native!("UserPromptSubmit"), "turn-a")).await;
    assert_eq!(state_of_native(&d).await, "terminou");
    assert_eq!(settled(&d, 1).await, 1, "{:?}", d.fake.shown());

    // The next turn starts as usual.
    report(&d, &of_turn(native!("UserPromptSubmit"), "turn-b")).await;
    assert_eq!(state_of_native(&d).await, "rodando");
    d.stop().await;
}
