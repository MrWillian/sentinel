//! The `workspace` of `GET /v1/sessions` (AD-068), against a fake Orca CLI in
//! `ORCA_CLI_BIN_DIR` that records every call.

mod common;

use common::*;
use serde_json::{json, Value};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use tokio::sync::{Mutex, MutexGuard};

/// Tests share one fake CLI directory and `calls.log`, so they run one at a
/// time; otherwise a no-call assertion could see another test's CLI call.
static SERIAL: Mutex<()> = Mutex::const_new(());

async fn serial() -> MutexGuard<'static, ()> {
    SERIAL.lock().await
}

/// One fake CLI for the whole binary, because the variable is process wide.
/// Each worktree id answers with `<id>.json` and waits while `<id>.hold` exists.
fn cli_dir() -> &'static PathBuf {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        let dir = std::env::temp_dir().join(format!("sentinel-workspace-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let cli = dir.join("orca");
        std::fs::write(
            &cli,
            "#!/bin/sh\n\
             dir=$(dirname \"$0\")\n\
             printf '%s\\n' \"$*\" >> \"$dir/calls.log\"\n\
             id=${4#id:}\n\
             n=0\n\
             while [ -e \"$dir/$id.hold\" ] && [ $n -lt 400 ]; do sleep 0.02; n=$((n+1)); done\n\
             cat \"$dir/$id.json\"\n",
        )
        .unwrap();
        std::fs::set_permissions(&cli, std::fs::Permissions::from_mode(0o755)).unwrap();
        unsafe {
            std::env::remove_var("ORCA_CLI_COMMAND");
            std::env::set_var("ORCA_CLI_BIN_DIR", &dir);
        }
        dir
    })
}

fn raw_reply(id: &str, reply: &str) {
    std::fs::write(cli_dir().join(format!("{id}.json")), reply).unwrap();
}

fn reply(id: &str, display_name: &str) {
    raw_reply(
        id,
        &json!({"ok": true, "result": {"worktree": {"displayName": display_name}}}).to_string(),
    );
}

fn hold(id: &str) {
    std::fs::write(cli_dir().join(format!("{id}.hold")), "").unwrap();
}

fn release(id: &str) {
    std::fs::remove_file(cli_dir().join(format!("{id}.hold"))).unwrap();
}

fn all_calls() -> Vec<String> {
    std::fs::read_to_string(cli_dir().join("calls.log"))
        .unwrap_or_default()
        .lines()
        .map(str::to_string)
        .collect()
}

fn calls(id: &str) -> Vec<String> {
    all_calls()
        .into_iter()
        .filter(|line| line.split(' ').any(|arg| arg == format!("id:{id}")))
        .collect()
}

async fn wait_call(id: &str) {
    let started = Instant::now();
    while calls(id).is_empty() {
        assert!(
            started.elapsed() < Duration::from_secs(3),
            "no call for {id}"
        );
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

/// Time for an answer already asked for to reach the state.
async fn settle() {
    tokio::time::sleep(Duration::from_millis(600)).await;
}

async fn start(tag: &str) -> Daemon {
    cli_dir();
    let _ = std::fs::remove_file(cli_dir().join("calls.log"));
    Daemon::start(tag, config(30)).await
}

fn event(session: &str, origin: Option<&str>) -> String {
    let mut body = json!({
        "session_id": session,
        "cwd": "/home/user/demo",
        "hook_event": "UserPromptSubmit",
    });
    if let Some(id) = origin {
        body["origin"] = json!({"kind": "orca", "id": id});
    }
    body.to_string()
}

async fn send(d: &Daemon, session: &str, origin: Option<&str>) {
    let body = event(session, origin);
    assert_eq!(d.call("POST", "/v1/event", Some(&body)).await.0, 202);
}

async fn listed(d: &Daemon, session: &str) -> Value {
    let (status, raw) = d.call("GET", "/v1/sessions", None).await;
    assert_eq!(status, 200);
    let body: Value = serde_json::from_str(&raw).unwrap();
    body["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == session)
        .unwrap_or_else(|| panic!("{session} not listed: {raw}"))
        .clone()
}

async fn wait_workspace(d: &Daemon, session: &str, name: &str) {
    let started = Instant::now();
    loop {
        let found = listed(d, session).await;
        if found["workspace"] == name {
            return;
        }
        assert!(
            started.elapsed() < Duration::from_secs(3),
            "expected workspace {name:?}: {found}"
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

fn has_workspace(session: &Value) -> bool {
    session.as_object().unwrap().contains_key("workspace")
}

#[tokio::test(flavor = "multi_thread")]
async fn workspace_is_listed_from_the_orca_origin() {
    let _serial = serial().await;
    let d = start("ws-listed").await;
    reply("w-listed", "danio");
    send(&d, "s1", Some("w-listed")).await;
    wait_workspace(&d, "s1", "danio").await;
    assert_eq!(
        calls("w-listed"),
        ["worktree show --worktree id:w-listed --json"]
    );
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn several_events_query_orca_once() {
    let _serial = serial().await;
    let d = start("ws-once").await;
    reply("w-once", "danio");
    hold("w-once");
    for _ in 0..4 {
        send(&d, "s1", Some("w-once")).await;
    }
    wait_call("w-once").await;
    release("w-once");
    wait_workspace(&d, "s1", "danio").await;
    send(&d, "s1", Some("w-once")).await;
    settle().await;
    assert_eq!(calls("w-once").len(), 1);
    assert_eq!(listed(&d, "s1").await["workspace"], "danio");
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn session_without_origin_has_no_workspace_and_no_query() {
    let _serial = serial().await;
    let d = start("ws-none").await;
    send(&d, "s1", None).await;
    send(&d, "s2", Some("")).await;
    settle().await;
    for id in ["s1", "s2"] {
        assert!(!has_workspace(&listed(&d, id).await), "{id}");
        // A lookup is recorded before the CLI runs: none was started.
        assert!(d
            .state
            .lock()
            .await
            .session(id)
            .unwrap()
            .workspace
            .is_none());
    }
    assert!(all_calls().is_empty(), "{:?}", all_calls());
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn failed_lookup_leaves_the_field_absent_and_is_not_retried() {
    let _serial = serial().await;
    let d = start("ws-failed").await;
    raw_reply(
        "w-refused",
        r#"{"ok":false,"error":{"code":"selector_not_found"},"result":{"worktree":{"displayName":"x"}}}"#,
    );
    raw_reply("w-unnamed", r#"{"ok":true,"result":{"worktree":{}}}"#);
    raw_reply("w-garbage", "not json");
    // `w-silent` has no reply file: the CLI fails and prints nothing.
    let cases = ["w-refused", "w-unnamed", "w-garbage", "w-silent"];
    for id in cases {
        send(&d, id, Some(id)).await;
        wait_call(id).await;
    }
    settle().await;
    for id in cases {
        send(&d, id, Some(id)).await;
    }
    settle().await;
    for id in cases {
        assert!(!has_workspace(&listed(&d, id).await), "{id}");
        assert_eq!(calls(id).len(), 1, "{id}");
    }
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn timed_out_lookup_leaves_the_field_absent_and_is_not_retried() {
    let _serial = serial().await;
    let d = start("ws-timeout").await;
    reply("w-timeout", "danio");
    hold("w-timeout");
    send(&d, "s1", Some("w-timeout")).await;
    wait_call("w-timeout").await;
    tokio::time::sleep(Duration::from_millis(5500)).await;
    assert!(!has_workspace(&listed(&d, "s1").await));
    release("w-timeout");
    settle().await;
    send(&d, "s1", Some("w-timeout")).await;
    settle().await;
    assert!(!has_workspace(&listed(&d, "s1").await));
    assert_eq!(calls("w-timeout").len(), 1);
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn events_do_not_wait_for_the_orca_cli() {
    let _serial = serial().await;
    let d = start("ws-nowait").await;
    reply("w-nowait", "danio");
    reply("w-nowait-ask", "danio");
    hold("w-nowait");
    hold("w-nowait-ask");

    let started = Instant::now();
    send(&d, "s1", Some("w-nowait")).await;
    assert!(
        started.elapsed() < Duration::from_secs(1),
        "{:?}",
        started.elapsed()
    );
    wait_call("w-nowait").await;
    assert!(!has_workspace(&listed(&d, "s1").await));

    // A permission request is notified while the CLI is still silent.
    let ask = json!({
        "session_id": "s2",
        "cwd": "/home/user/demo",
        "hook_event": "PermissionRequest",
        "tool": "Bash",
        "input": {"command": "ls"},
        "origin": {"kind": "orca", "id": "w-nowait-ask"},
    })
    .to_string();
    let addr = d.addr;
    let request = tokio::spawn(async move {
        let auth = format!("Bearer {TOKEN}");
        http(addr, "POST", "/v1/permission", Some(&auth), Some(&ask)).await
    });
    let shown = d.wait_shown(1, Duration::from_secs(1)).await;
    wait_call("w-nowait-ask").await;
    assert!(!has_workspace(&listed(&d, "s2").await));

    release("w-nowait");
    release("w-nowait-ask");
    wait_workspace(&d, "s1", "danio").await;
    wait_workspace(&d, "s2", "danio").await;
    d.fake.click(shown[0].0, "deny");
    assert_eq!(request.await.unwrap().0, 200);
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn stream_publishes_the_workspace_when_it_arrives() {
    let _serial = serial().await;
    let d = start("ws-stream").await;
    reply("w-stream", "danio");
    hold("w-stream");
    let mut stream = SseClient::open(d.addr).await;
    assert_eq!(
        stream.next_event(Duration::from_secs(2)).await.event,
        "snapshot"
    );
    send(&d, "s1", Some("w-stream")).await;
    let first = stream.next_event(Duration::from_secs(2)).await;
    assert_eq!(first.event, "session");
    let first: Value = serde_json::from_str(&first.data).unwrap();
    assert!(!has_workspace(&first), "{first}");

    wait_call("w-stream").await;
    release("w-stream");
    let next = stream.next_event(Duration::from_secs(3)).await;
    assert_eq!(next.event, "session");
    let next: Value = serde_json::from_str(&next.data).unwrap();
    assert_eq!(next["id"], "s1");
    assert_eq!(next["workspace"], "danio");
    drop(stream);
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn changed_worktree_is_queried_again() {
    let _serial = serial().await;
    let d = start("ws-changed").await;
    reply("w-first", "danio");
    reply("w-second", "tern");
    reply("w-late", "atrasado");
    send(&d, "s1", Some("w-first")).await;
    wait_workspace(&d, "s1", "danio").await;

    // The old name leaves before the new one is known.
    hold("w-late");
    send(&d, "s1", Some("w-late")).await;
    wait_call("w-late").await;
    assert!(!has_workspace(&listed(&d, "s1").await));

    send(&d, "s1", Some("w-second")).await;
    wait_workspace(&d, "s1", "tern").await;
    // An answer for a worktree the session already left changes nothing.
    release("w-late");
    settle().await;
    send(&d, "s1", Some("w-second")).await;
    settle().await;
    assert_eq!(listed(&d, "s1").await["workspace"], "tern");
    for id in ["w-first", "w-late", "w-second"] {
        assert_eq!(calls(id).len(), 1, "{id}");
    }
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn workspace_name_is_escaped_like_the_session_name() {
    let _serial = serial().await;
    let d = start("ws-escaped").await;
    reply("w-escaped", "da\u{7}ni\u{200b}o\nx\u{202e}");
    send(&d, "s1", Some("w-escaped")).await;
    wait_workspace(&d, "s1", "da\\u{07}ni\\u{200b}o\\nx\\u{202e}").await;
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn workspace_name_is_capped_at_120_visible_chars() {
    let _serial = serial().await;
    let d = start("ws-capped").await;
    let cases = [
        ("w-exact", "a".repeat(120), "a".repeat(120)),
        ("w-long", "é".repeat(200), "é".repeat(120)),
        // `\u{200b}` takes 8 characters: it fits after 112, not after 113.
        (
            "w-fits",
            format!("{}\u{200b}z", "a".repeat(112)),
            format!("{}\\u{{200b}}", "a".repeat(112)),
        ),
        (
            "w-split",
            format!("{}\u{200b}z", "a".repeat(113)),
            "a".repeat(113),
        ),
    ];
    for (id, given, expected) in &cases {
        reply(id, given);
        send(&d, id, Some(id)).await;
        wait_workspace(&d, id, expected).await;
    }
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn blank_workspace_name_is_absent() {
    let _serial = serial().await;
    let d = start("ws-blank").await;
    for (id, name) in [("w-empty", ""), ("w-spaces", "  \t ")] {
        reply(id, name);
        send(&d, id, Some(id)).await;
        wait_call(id).await;
    }
    settle().await;
    for id in ["w-empty", "w-spaces"] {
        assert!(!has_workspace(&listed(&d, id).await), "{id}");
    }
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn workspace_of_a_gone_session_is_discarded() {
    let _serial = serial().await;
    let d = start("ws-gone").await;
    reply("w-gone", "danio");
    hold("w-gone");
    send(&d, "s1", Some("w-gone")).await;
    wait_call("w-gone").await;
    let version = {
        let mut st = d.state.lock().await;
        st.expire(Instant::now() + Duration::from_secs(2 * 60 * 60));
        assert!(st.session("s1").is_none());
        st.version()
    };
    release("w-gone");
    settle().await;
    let st = d.state.lock().await;
    assert!(st.snapshot().sessions.is_empty());
    assert_eq!(
        st.version(),
        version,
        "a discarded answer publishes nothing"
    );
    drop(st);
    d.stop().await;
}
