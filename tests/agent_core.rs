//! Núcleo agnóstico: agente na sessão, chave por agente e retomada (P1 Núcleo).

mod common;

use common::*;
use sentinel::procinfo::ProcId;
use serde_json::{json, Value};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

fn fake_process(tag: &str, name: &str) -> (std::path::PathBuf, Child, u32, u64) {
    let dir = std::env::temp_dir().join(format!(
        "sentinel-agent-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let bin = dir.join(name);
    std::os::unix::fs::symlink("/bin/sh", &bin).unwrap();
    let child = Command::new(&bin)
        .arg("-c")
        .arg("sleep 30")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let pid = child.id();
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap();
    let rest = &stat[stat.rfind(')').unwrap() + 1..];
    let starttime = rest.split_whitespace().nth(19).unwrap().parse().unwrap();
    (dir, child, pid, starttime)
}

async fn sessions(d: &Daemon) -> Vec<Value> {
    let (status, raw) = d.call("GET", "/v1/sessions", None).await;
    assert_eq!(status, 200);
    let v: Value = serde_json::from_str(&raw).unwrap();
    v["sessions"].as_array().unwrap().clone()
}

#[tokio::test(flavor = "multi_thread")]
async fn old_bodies_without_agent_list_the_session_as_claude() {
    let d = Daemon::start("agent-old", config(30)).await;
    let (status, _) = d
        .call(
            "POST",
            "/v1/event",
            Some(&stop_event_json("s1", "/p/a", "fim")),
        )
        .await;
    assert_eq!(status, 202);
    let list = sessions(&d).await;
    assert_eq!(list.len(), 1);
    assert_eq!(list[0]["id"], "s1");
    assert_eq!(list[0]["agent"], "claude");
    assert_eq!(list[0]["observe_only"], false);
    assert!(list[0]["observe_reason"].is_null());
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn agent_field_is_listed_in_sessions() {
    let d = Daemon::start("agent-listed", config(30)).await;
    let body = json!({
        "session_id": "s1",
        "cwd": "/p/a",
        "hook_event": "Stop",
        "last_assistant_message": "fim",
        "agent": "opencode",
    })
    .to_string();
    let (status, _) = d.call("POST", "/v1/event", Some(&body)).await;
    assert_eq!(status, 202);
    let list = sessions(&d).await;
    assert_eq!(list.len(), 1);
    assert_eq!(list[0]["id"], "opencode:s1");
    assert_eq!(list[0]["agent"], "opencode");
    assert_eq!(list[0]["observe_only"], false);
    assert!(list[0]["observe_reason"].is_null());
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn agent_pid_is_preferred_over_claude_pid() {
    let d = Daemon::start("agent-pid", config(30)).await;
    let (claude_dir, mut claude, claude_pid, claude_start) = fake_process("pid-claude", "claude");
    let (opencode_dir, mut opencode, opencode_pid, opencode_start) =
        fake_process("pid-opencode", "opencode");
    let body = json!({
        "session_id": "s1",
        "cwd": "/p/a",
        "hook_event": "Stop",
        "agent": "opencode",
        "claude_pid": claude_pid,
        "claude_starttime": claude_start,
        "agent_pid": opencode_pid,
        "agent_starttime": opencode_start,
    })
    .to_string();
    let (status, _) = d.call("POST", "/v1/event", Some(&body)).await;
    assert_eq!(status, 202);
    {
        let st = d.state.lock().await;
        let session = st.session("opencode:s1").unwrap();
        assert_eq!(
            session.claude,
            Some(ProcId {
                pid: opencode_pid,
                starttime: opencode_start,
            })
        );
    }
    let _ = claude.kill();
    let _ = opencode.kill();
    let _ = claude.wait();
    let _ = opencode.wait();
    let _ = std::fs::remove_dir_all(claude_dir);
    let _ = std::fs::remove_dir_all(opencode_dir);
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn same_session_id_in_two_agents_is_two_sessions() {
    let d = Daemon::start("agent-two", config(30)).await;
    let claude = json!({
        "session_id": "s1",
        "cwd": "/p/a",
        "hook_event": "Stop",
        "last_assistant_message": "fim",
    })
    .to_string();
    let opencode = json!({
        "session_id": "s1",
        "cwd": "/p/a",
        "hook_event": "Stop",
        "last_assistant_message": "fim",
        "agent": "opencode",
    })
    .to_string();
    assert_eq!(d.call("POST", "/v1/event", Some(&claude)).await.0, 202);
    assert_eq!(d.call("POST", "/v1/event", Some(&opencode)).await.0, 202);
    let mut list = sessions(&d).await;
    list.sort_by_key(|s| s["id"].as_str().unwrap().to_string());
    assert_eq!(list.len(), 2);
    assert_eq!(list[0]["id"], "opencode:s1");
    assert_eq!(list[0]["agent"], "opencode");
    assert_eq!(list[1]["id"], "s1");
    assert_eq!(list[1]["agent"], "claude");
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn observe_only_session_lists_flag_and_reason() {
    let d = Daemon::start("agent-observe", config(30)).await;
    let body = json!({
        "session_id": "s1",
        "cwd": "/p/a",
        "hook_event": "UserPromptSubmit",
        "agent": "cursor",
    })
    .to_string();
    assert_eq!(d.call("POST", "/v1/event", Some(&body)).await.0, 202);
    let list = sessions(&d).await;
    assert_eq!(list.len(), 1);
    assert_eq!(list[0]["id"], "cursor:s1");
    assert_eq!(list[0]["agent"], "cursor");
    assert_eq!(list[0]["observe_only"], true);
    assert_eq!(
        list[0]["observe_reason"],
        "o Cursor não avisa o Sentinel quando pede permissão"
    );
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn observe_only_permission_request_creates_no_pending() {
    let d = Daemon::start("agent-observe-perm", config(30)).await;
    let prompt = json!({
        "session_id": "s1",
        "cwd": "/p/a",
        "hook_event": "UserPromptSubmit",
        "agent": "cursor",
    })
    .to_string();
    assert_eq!(d.call("POST", "/v1/event", Some(&prompt)).await.0, 202);
    let perm = json!({
        "session_id": "s1",
        "cwd": "/p/a",
        "hook_event": "PermissionRequest",
        "tool": "Bash",
        "input": { "command": "ls" },
        "permission_suggestions": [],
        "agent": "cursor",
    })
    .to_string();
    let (status, raw) = d.call("POST", "/v1/permission", Some(&perm)).await;
    assert_eq!(status, 200);
    let v: Value = serde_json::from_str(&raw).unwrap();
    assert!(v["decision"].is_null());
    let list = sessions(&d).await;
    assert_eq!(list.len(), 1);
    assert_eq!(list[0]["id"], "cursor:s1");
    assert_eq!(list[0]["observe_only"], true);
    assert_eq!(list[0]["state"], "rodando");
    assert!(list[0]["pending"].as_array().unwrap().is_empty());
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn unknown_agent_is_a_400_and_creates_no_session() {
    let d = Daemon::start("agent-unknown", config(30)).await;
    let event = json!({
        "session_id": "s1",
        "cwd": "/p/a",
        "hook_event": "Stop",
        "agent": "outro-agente",
    })
    .to_string();
    let perm = json!({
        "session_id": "s1",
        "cwd": "/p/a",
        "hook_event": "PermissionRequest",
        "tool": "Bash",
        "input": { "command": "ls" },
        "agent": "outro-agente",
    })
    .to_string();
    assert_eq!(d.call("POST", "/v1/event", Some(&event)).await.0, 400);
    assert_eq!(d.call("POST", "/v1/permission", Some(&perm)).await.0, 400);
    assert!(sessions(&d).await.is_empty());
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn agent_routes_require_the_token() {
    let d = Daemon::start("agent-token", config(30)).await;
    let event = json!({
        "session_id": "s1",
        "cwd": "/p/a",
        "hook_event": "Stop",
        "agent": "opencode",
    })
    .to_string();
    let perm = json!({
        "session_id": "s1",
        "cwd": "/p/a",
        "hook_event": "PermissionRequest",
        "tool": "Bash",
        "input": { "command": "ls" },
        "agent": "opencode",
    })
    .to_string();
    let wrong = format!("Bearer {}", "f".repeat(64));
    let envelope = json!({
        "event": { "type": "session.execution.started", "data": { "sessionID": "s1" } },
        "directory": "/p/a",
    })
    .to_string();
    for (path, body) in [
        ("/v1/event", event.as_str()),
        ("/v1/permission", perm.as_str()),
        ("/v1/agents/opencode/event", envelope.as_str()),
    ] {
        let (status, _) = http(d.addr, "POST", path, None, Some(body)).await;
        assert_eq!(status, 401, "{path} without token");
        let (status, _) = http(d.addr, "POST", path, Some(&wrong), Some(body)).await;
        assert_eq!(status, 401, "{path} with wrong token");
    }
    assert!(sessions(&d).await.is_empty());
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn claude_id_with_reserved_prefix_does_not_collide_with_agent_key() {
    for (prefix, agent) in [("opencode", "opencode"), ("cursor", "cursor")] {
        let d = Daemon::start(&format!("agent-prefix-{prefix}"), config(30)).await;
        let claude = json!({
            "session_id": format!("{prefix}:shared"),
            "cwd": "/p/a",
            "hook_event": "Stop",
            "last_assistant_message": "fim",
        })
        .to_string();
        let other = json!({
            "session_id": "shared",
            "cwd": "/p/b",
            "hook_event": "Stop",
            "last_assistant_message": "fim",
            "agent": agent,
        })
        .to_string();
        assert_eq!(d.call("POST", "/v1/event", Some(&claude)).await.0, 202);
        assert_eq!(d.call("POST", "/v1/event", Some(&other)).await.0, 202);
        let list = sessions(&d).await;
        assert_eq!(list.len(), 2, "{prefix}");
        let claude_key = format!("claude:{prefix}:shared");
        assert!(
            list.iter()
                .any(|s| s["id"] == claude_key.as_str() && s["agent"] == "claude"),
            "{prefix}: {list:?}"
        );
        assert!(
            list.iter()
                .any(|s| s["id"] == format!("{prefix}:shared").as_str() && s["agent"] == agent),
            "{prefix}: {list:?}"
        );
        // The raw Claude id stays intact for resume.
        let st = d.state.lock().await;
        assert_eq!(
            st.session(&claude_key).unwrap().id,
            format!("{prefix}:shared")
        );
        drop(st);
        d.stop().await;
    }
}

async fn integrations(d: &Daemon) -> Vec<Value> {
    let (status, raw) = d.call("GET", "/v1/integrations", None).await;
    assert_eq!(status, 200);
    serde_json::from_str::<Value>(&raw)
        .unwrap()
        .as_array()
        .unwrap()
        .clone()
}

#[tokio::test(flavor = "multi_thread")]
async fn unrecognized_event_is_listed_in_integrations() {
    let d = Daemon::start("integration-listed", config(30)).await;
    let body = json!({
        "session_id": "s1",
        "cwd": "/p/a",
        "hook_event": "FutureEvent",
        "agent": "opencode",
    })
    .to_string();
    let (status, _) = d.call("POST", "/v1/event", Some(&body)).await;
    assert_eq!(status, 202);
    let list = integrations(&d).await;
    assert_eq!(list.len(), 1);
    assert_eq!(list[0]["agent"], "opencode");
    let since = list[0]["since"].as_str().unwrap();
    assert!(since.ends_with('Z') && since.contains('T'), "{since}");
    assert!(sessions(&d).await.is_empty());
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn unrecognized_event_keeps_the_last_known_state() {
    let d = Daemon::start("integration-state", config(30)).await;
    let prompt = json!({
        "session_id": "s1",
        "cwd": "/p/a",
        "hook_event": "UserPromptSubmit",
        "agent": "opencode",
    })
    .to_string();
    let stop = json!({
        "session_id": "s1",
        "cwd": "/p/a",
        "hook_event": "Stop",
        "last_assistant_message": "fim",
        "agent": "opencode",
    })
    .to_string();
    assert_eq!(d.call("POST", "/v1/event", Some(&prompt)).await.0, 202);
    assert_eq!(d.call("POST", "/v1/event", Some(&stop)).await.0, 202);
    let before = sessions(&d).await;
    assert_eq!(before[0]["state"], "terminou");

    let unknown = json!({
        "session_id": "s1",
        "cwd": "/p/a",
        "hook_event": "FutureEvent",
        "agent": "opencode",
    })
    .to_string();
    assert_eq!(d.call("POST", "/v1/event", Some(&unknown)).await.0, 202);
    let after = sessions(&d).await;
    assert_eq!(after, before);
    assert_eq!(after[0]["state"], "terminou");
    assert_eq!(after[0]["last_event"], "Stop");
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn unknown_agent_name_is_recorded_as_desconhecido_never_the_body_text() {
    let d = Daemon::start("integration-unknown", config(30)).await;
    let secret = "intruso-<script>alert(1)</script>";
    let body = json!({
        "session_id": "s1",
        "cwd": "/p/a",
        "hook_event": "Stop",
        "agent": secret,
    })
    .to_string();
    assert_eq!(d.call("POST", "/v1/event", Some(&body)).await.0, 400);
    let (_, raw) = d.call("GET", "/v1/integrations", None).await;
    let list: Vec<Value> = serde_json::from_str(&raw).unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0]["agent"], "desconhecido");
    assert!(!raw.contains("intruso"), "{raw}");
    assert!(!raw.contains("script"), "{raw}");
    assert!(!raw.contains(secret), "{raw}");
    assert!(sessions(&d).await.is_empty());
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn warning_clears_after_a_recognized_event_of_the_same_agent() {
    let d = Daemon::start("integration-clear", config(30)).await;
    let unknown = json!({
        "session_id": "s1",
        "cwd": "/p/a",
        "hook_event": "FutureEvent",
        "agent": "opencode",
    })
    .to_string();
    assert_eq!(d.call("POST", "/v1/event", Some(&unknown)).await.0, 202);
    assert_eq!(integrations(&d).await.len(), 1);

    // A recognized event of another agent does not clear opencode's warning.
    let other = json!({
        "session_id": "c1",
        "cwd": "/p/a",
        "hook_event": "Stop",
        "agent": "cursor",
    })
    .to_string();
    assert_eq!(d.call("POST", "/v1/event", Some(&other)).await.0, 202);
    assert_eq!(integrations(&d).await.len(), 1);
    assert_eq!(integrations(&d).await[0]["agent"], "opencode");

    let recognized = json!({
        "session_id": "s1",
        "cwd": "/p/a",
        "hook_event": "Stop",
        "agent": "opencode",
    })
    .to_string();
    assert_eq!(d.call("POST", "/v1/event", Some(&recognized)).await.0, 202);
    assert!(integrations(&d).await.is_empty());
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn warning_stays_until_restart_without_a_recognized_event() {
    let d = Daemon::start("integration-stays", config(30)).await;
    let unknown = json!({
        "session_id": "s1",
        "cwd": "/p/a",
        "hook_event": "FutureEvent",
        "agent": "cursor",
    })
    .to_string();
    assert_eq!(d.call("POST", "/v1/event", Some(&unknown)).await.0, 202);
    let first = integrations(&d).await;
    assert_eq!(first[0]["agent"], "cursor");
    // A second unrecognized event keeps the first instant.
    let later = json!({
        "session_id": "s1",
        "cwd": "/p/a",
        "hook_event": "AnotherFutureEvent",
        "agent": "cursor",
    })
    .to_string();
    assert_eq!(d.call("POST", "/v1/event", Some(&later)).await.0, 202);
    assert_eq!(integrations(&d).await, first);
    d.stop().await;

    // Warnings are in memory only: a restarted daemon starts without them.
    let restarted = Daemon::start("integration-restarted", config(30)).await;
    assert!(integrations(&restarted).await.is_empty());
    restarted.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_daemon_names_the_agent_only_with_two_agents_in_use() {
    let d = Daemon::start("agent-label", config(30)).await;
    let claude = stop_event_json("s1", "/p/a", "fim");
    assert_eq!(d.call("POST", "/v1/event", Some(&claude)).await.0, 202);
    let shown = d.wait_shown(1, Duration::from_secs(5)).await;
    assert_eq!(shown[0].1.title, "a");
    assert_eq!(shown[0].1.body, "fim");

    let other = json!({
        "session_id": "s2",
        "cwd": "/p/b",
        "hook_event": "Stop",
        "last_assistant_message": "feito",
        "agent": "opencode",
    })
    .to_string();
    assert_eq!(d.call("POST", "/v1/event", Some(&other)).await.0, 202);
    let shown = d.wait_shown(2, Duration::from_secs(5)).await;
    assert_eq!(shown[1].1.title, "opencode · b");
    assert_eq!(shown[1].1.body, "opencode: feito");

    let ask = permission_json("s1", "/p/a", "ls", false);
    let addr = d.addr;
    let request = tokio::spawn(async move {
        let auth = format!("Bearer {TOKEN}");
        http(addr, "POST", "/v1/permission", Some(&auth), Some(&ask)).await
    });
    let shown = d.wait_shown(3, Duration::from_secs(5)).await;
    assert_eq!(shown[2].1.title, "Claude · a");
    assert!(
        shown[2].1.body.starts_with("Claude: "),
        "{}",
        shown[2].1.body
    );
    request.abort();
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn status_command_prints_the_integration_line_of_the_daemon() {
    let d = Daemon::start("agent-status", config(30)).await;
    let body = json!({
        "session_id": "s1",
        "cwd": "/p/a",
        "hook_event": "FutureEvent",
        "agent": "opencode",
    })
    .to_string();
    assert_eq!(d.call("POST", "/v1/event", Some(&body)).await.0, 202);
    std::fs::create_dir_all(&d.paths.config_dir).unwrap();
    std::fs::write(d.paths.token_file(), TOKEN).unwrap();
    let (paths, mut cfg) = (d.paths.clone(), config(30));
    cfg.port = d.addr.port();
    let printed = tokio::task::spawn_blocking(move || {
        let mut out = Vec::new();
        assert_eq!(sentinel::status::run(&paths, &cfg, &mut out), 0);
        String::from_utf8(out).unwrap()
    })
    .await
    .unwrap();
    assert!(
        printed.contains("integração opencode: eventos não reconhecidos desde "),
        "{printed}"
    );
    d.stop().await;
}
