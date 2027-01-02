//! opencode: the plugin's route, the request cycle and the reply (P1 opencode).

mod common;

use common::opencode_plugin::Plugin;
use common::*;
use serde_json::{json, Value};
use std::time::{Duration, Instant};
use tokio::io::AsyncWriteExt;
use tokio::task::JoinHandle;

const ROUTE: &str = "/v1/agents/opencode/event";
const ASKED_SESSION: &str = "opencode:ses_d698f4c2fffesMiyMRyvXUH9iY";
const PER: &str = "per_29670b625001cjbB3kejMWHPaw";

macro_rules! fixture {
    ($name:literal) => {
        include_str!(concat!("fixtures/agents/opencode/2.6.5/", $name, ".json"))
    };
}

fn wrap(event: Value) -> String {
    json!({ "event": event, "directory": "/p/demo", "text": "Pronto." }).to_string()
}

fn envelope(fixture: &str) -> String {
    wrap(serde_json::from_str(fixture).unwrap())
}

/// The fixture with another session id, so two sessions can be told apart.
fn envelope_of(fixture: &str, session: &str) -> String {
    let mut event: Value = serde_json::from_str(fixture).unwrap();
    event["data"]["sessionID"] = json!(session);
    event["id"] = json!(format!("evt_{session}"));
    wrap(event)
}

async fn post(d: &Daemon, body: &str) -> u16 {
    d.call("POST", ROUTE, Some(body)).await.0
}

/// The plugin's long request: it answers only when the request is over.
fn ask(d: &Daemon, body: String) -> JoinHandle<(u16, Value)> {
    let addr = d.addr;
    tokio::spawn(async move {
        let auth = format!("Bearer {TOKEN}");
        let (status, raw) = http(addr, "POST", ROUTE, Some(&auth), Some(&body)).await;
        (status, serde_json::from_str(&raw).unwrap())
    })
}

async fn finished(handle: JoinHandle<(u16, Value)>) -> (u16, Value) {
    tokio::time::timeout(Duration::from_secs(5), handle)
        .await
        .expect("the request was not answered")
        .unwrap()
}

async fn sessions(d: &Daemon) -> Vec<Value> {
    let (status, raw) = d.call("GET", "/v1/sessions", None).await;
    assert_eq!(status, 200);
    let v: Value = serde_json::from_str(&raw).unwrap();
    v["sessions"].as_array().unwrap().clone()
}

async fn session(d: &Daemon, id: &str) -> Value {
    let list = sessions(d).await;
    list.iter()
        .find(|s| s["id"] == id)
        .unwrap_or_else(|| panic!("no session {id} in {list:?}"))
        .clone()
}

async fn wait_session(d: &Daemon, id: &str, ready: impl Fn(&Value) -> bool) -> Value {
    let start = Instant::now();
    loop {
        if let Some(found) = sessions(d).await.into_iter().find(|s| s["id"] == id) {
            if ready(&found) {
                return found;
            }
        }
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "{id} never became ready"
        );
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

async fn pending(d: &Daemon) -> Value {
    wait_session(d, ASKED_SESSION, |s| {
        !s["pending"].as_array().unwrap().is_empty()
    })
    .await
}

async fn integrations(d: &Daemon) -> Vec<Value> {
    let (_, raw) = d.call("GET", "/v1/integrations", None).await;
    serde_json::from_str::<Value>(&raw)
        .unwrap()
        .as_array()
        .unwrap()
        .clone()
}

#[tokio::test(flavor = "multi_thread")]
async fn opencode_execution_started_lists_a_running_opencode_session() {
    let d = Daemon::start("oc-started", config(30)).await;
    assert_eq!(
        post(&d, &envelope(fixture!("session.execution.started"))).await,
        202
    );
    let s = session(&d, ASKED_SESSION).await;
    assert_eq!(s["agent"], "opencode");
    assert_eq!(s["state"], "rodando");
    assert_eq!(s["cwd"], "/p/demo");
    assert_eq!(s["observe_only"], false);
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn opencode_execution_succeeded_marks_terminou() {
    let d = Daemon::start("oc-succeeded", config(30)).await;
    post(&d, &envelope(fixture!("session.execution.started"))).await;
    assert_eq!(
        post(&d, &envelope(fixture!("session.execution.succeeded"))).await,
        202
    );
    let s = session(&d, ASKED_SESSION).await;
    assert_eq!(s["state"], "terminou");
    assert_eq!(s["snippet"], "Pronto.");
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn opencode_interrupted_or_failed_execution_marks_terminou() {
    let d = Daemon::start("oc-interrupted", config(30)).await;
    for (name, id) in [
        (fixture!("session.execution.interrupted"), "ses_stopped"),
        (fixture!("session.execution.failed"), "ses_failed"),
    ] {
        post(&d, &envelope_of(fixture!("session.execution.started"), id)).await;
        let mut event: Value = serde_json::from_str(name).unwrap();
        event["data"]["sessionID"] = json!(id);
        assert_eq!(post(&d, &wrap(event)).await, 202);
        let s = session(&d, &format!("opencode:{id}")).await;
        assert_eq!(s["state"], "terminou", "{id}");
    }
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn duplicate_state_event_id_notifies_once() {
    let d = Daemon::start("oc-dup-event", config(30)).await;
    let done = envelope(fixture!("session.execution.succeeded"));
    assert_eq!(post(&d, &done).await, 202);
    assert_eq!(post(&d, &done).await, 202);
    d.wait_shown(1, Duration::from_secs(5)).await;
    // A third, different event marks that the repeat had time to show up.
    post(
        &d,
        &envelope_of(fixture!("session.execution.succeeded"), "ses_other"),
    )
    .await;
    let shown = d.wait_shown(2, Duration::from_secs(5)).await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(d.fake.shown().len(), 2, "{shown:?}");
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn opencode_form_created_marks_esperando() {
    let d = Daemon::start("oc-form", config(30)).await;
    assert_eq!(post(&d, &envelope(fixture!("form.created"))).await, 202);
    let s = session(&d, "opencode:ses_d698f2aeaffe1fKIA7NBSqutoD").await;
    assert_eq!(s["state"], "esperando");
    assert_eq!(s["snippet"], "Which color?");
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn opencode_permission_asked_creates_a_decidable_pending() {
    let d = Daemon::start("oc-asked", config(30)).await;
    let long = ask(&d, envelope(fixture!("permission.asked")));
    let s = pending(&d).await;
    assert_eq!(s["state"], "pede_permissao");
    let p = &s["pending"][0];
    assert_eq!(p["tool"], "shell");
    assert_eq!(p["subject"], "touch /tmp/p/marker");
    assert_eq!(p["can_always"], true);
    assert_eq!(p["can_decide"], true);
    assert!(!long.is_finished(), "the plugin's request stays open");
    long.abort();
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn permission_replied_elsewhere_closes_the_pending() {
    let d = Daemon::start("oc-replied", config(30)).await;
    let long = ask(&d, envelope(fixture!("permission.asked")));
    pending(&d).await;
    // A reply for a request nobody asked about changes nothing.
    let mut other: Value = serde_json::from_str(fixture!("permission.replied")).unwrap();
    other["data"]["requestID"] = json!("per_unknown");
    assert_eq!(post(&d, &wrap(other)).await, 202);
    assert_eq!(pending(&d).await["pending"].as_array().unwrap().len(), 1);

    assert_eq!(
        post(&d, &envelope(fixture!("permission.replied"))).await,
        202
    );
    let (status, answer) = finished(long).await;
    assert_eq!(status, 200);
    assert!(answer["decision"].is_null(), "{answer}");
    let s = wait_session(&d, ASKED_SESSION, |s| {
        s["pending"].as_array().unwrap().is_empty()
    })
    .await;
    assert_eq!(s["state"], "rodando", "the session goes on");
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn duplicate_permission_asked_keeps_one_pending() {
    let d = Daemon::start("oc-dup-asked", config(30)).await;
    let first = ask(&d, envelope(fixture!("permission.asked")));
    pending(&d).await;
    let (status, answer) = finished(ask(&d, envelope(fixture!("permission.asked")))).await;
    assert_eq!(status, 200);
    assert!(answer["decision"].is_null(), "{answer}");
    assert_eq!(pending(&d).await["pending"].as_array().unwrap().len(), 1);
    assert!(!first.is_finished());

    // Once answered, a late copy opens nothing either.
    assert!(d.state.lock().await.knows_external(PER));
    post(&d, &envelope(fixture!("permission.replied"))).await;
    finished(first).await;
    let (_, late) = finished(ask(&d, envelope(fixture!("permission.asked")))).await;
    assert!(late["decision"].is_null());
    let s = session(&d, ASKED_SESSION).await;
    assert!(s["pending"].as_array().unwrap().is_empty());
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn unrecognized_opencode_event_is_flagged_and_other_sessions_keep_working() {
    let d = Daemon::start("oc-unknown", config(30)).await;
    post(&d, &envelope(fixture!("session.execution.started"))).await;
    let unknown = json!({
        "id": "evt_new",
        "type": "session.execution.paused",
        "data": { "sessionID": "ses_d698f4c2fffesMiyMRyvXUH9iY" },
    });
    assert_eq!(post(&d, &wrap(unknown)).await, 202);
    let notes = integrations(&d).await;
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0]["agent"], "opencode");
    assert_eq!(session(&d, ASKED_SESSION).await["state"], "rodando");

    let claude = stop_event_json("s1", "/p/a", "fim");
    assert_eq!(d.call("POST", "/v1/event", Some(&claude)).await.0, 202);
    assert_eq!(session(&d, "s1").await["state"], "terminou");

    // An agent nobody knows is a 400; the body text never becomes a name.
    let (status, _) = d
        .call("POST", "/v1/agents/outro-agente/event", Some("{}"))
        .await;
    assert_eq!(status, 400);
    assert!(integrations(&d)
        .await
        .iter()
        .any(|n| n["agent"] == "desconhecido"));
    d.stop().await;
}

/// Answers the open request as the widget does.
async fn decide(d: &Daemon, action: &str) -> u16 {
    let s = pending(d).await;
    let id = s["pending"][0]["id"].as_str().unwrap().to_string();
    d.call(
        "POST",
        &format!("/v1/requests/{id}/decision"),
        Some(&json!({ "action": action }).to_string()),
    )
    .await
    .0
}

async fn answer_to(tag: &str, action: &str) -> (Daemon, Value) {
    let d = Daemon::start(tag, config(30)).await;
    let long = ask(&d, envelope(fixture!("permission.asked")));
    assert_eq!(decide(&d, action).await, 200);
    let (status, answer) = finished(long).await;
    assert_eq!(status, 200);
    (d, answer)
}

#[tokio::test(flavor = "multi_thread")]
async fn approve_once_sends_once_and_session_runs_again() {
    let (d, answer) = answer_to("oc-once", "approve").await;
    assert_eq!(answer, json!({ "decision": "once" }));
    let s = session(&d, ASKED_SESSION).await;
    assert_eq!(s["state"], "rodando");
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn always_sends_always() {
    let (d, answer) = answer_to("oc-always", "always").await;
    assert_eq!(answer, json!({ "decision": "always" }));
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn deny_sends_reject() {
    let (d, answer) = answer_to("oc-deny", "deny").await;
    assert_eq!(answer, json!({ "decision": "reject" }));
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn opencode_credential_is_never_read_nor_logged() {
    const SECRET: &str = "senha-de-teste-9f3c1a";
    let paths = temp_paths("oc-secret");
    // Both places opencode keeps its server password (spike, section 2).
    for dir in [".config/opencode", ".local/state/opencode"] {
        let dir = paths.home.join(dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("service.json"),
            json!({ "password": SECRET }).to_string(),
        )
        .unwrap();
    }
    let d = Daemon::start_with(paths, config(30)).await;
    post(&d, &envelope(fixture!("session.execution.started"))).await;
    let long = ask(&d, envelope(fixture!("permission.asked")));
    pending(&d).await;
    let cards = d.call("GET", "/v1/sessions", None).await.1;
    assert_eq!(decide(&d, "approve").await, 200);
    finished(long).await;
    post(&d, &envelope(fixture!("session.execution.succeeded"))).await;

    let shown = d.wait_shown(1, Duration::from_secs(5)).await;
    let log = std::fs::read_to_string(d.paths.events_file()).unwrap();
    assert!(log.contains("PermissionRequest"), "{log}");
    let integrations = d.call("GET", "/v1/integrations", None).await.1;
    let mut status = Vec::new();
    std::fs::create_dir_all(&d.paths.config_dir).unwrap();
    std::fs::write(d.paths.token_file(), TOKEN).unwrap();
    let (paths, mut cfg) = (d.paths.clone(), config(30));
    cfg.port = d.addr.port();
    let status = tokio::task::spawn_blocking(move || {
        assert_eq!(sentinel::status::run(&paths, &cfg, &mut status), 0);
        String::from_utf8(status).unwrap()
    })
    .await
    .unwrap();
    for (place, text) in [
        ("cards", cards),
        ("events.jsonl", log),
        ("integrations", integrations),
        ("status", status),
        ("notifications", format!("{shown:?}")),
    ] {
        assert!(!text.contains(SECRET), "{place}: {text}");
    }
    // Nothing in the daemon or in the plugin names the files that hold it.
    for source in [
        include_str!("../src/daemon/agents.rs"),
        include_str!("../src/daemon/opencode_client.rs"),
        include_str!("../src/agents/opencode.rs"),
        include_str!("../src/installer/agents/opencode_plugin.js"),
    ] {
        assert!(!source.contains("service.json") && !source.contains("OPENCODE_PASSWORD"));
    }
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn pending_without_decision_closes_at_the_timeout() {
    let d = Daemon::start("oc-timeout", config(1)).await;
    let (status, answer) = finished(ask(&d, envelope(fixture!("permission.asked")))).await;
    assert_eq!(status, 200);
    assert_eq!(answer, json!({ "decision": null }));
    let s = wait_session(&d, ASKED_SESSION, |s| {
        s["pending"].as_array().unwrap().is_empty()
    })
    .await;
    assert_eq!(s["state"], "esperando");
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn plugin_connection_lost_closes_the_pending() {
    let d = Daemon::start("oc-lost", config(30)).await;
    let body = envelope(fixture!("permission.asked"));
    let auth = format!("Bearer {TOKEN}");
    let mut socket = tokio::net::TcpStream::connect(d.addr).await.unwrap();
    socket
        .write_all(request_text("POST", ROUTE, Some(&auth), Some(&body)).as_bytes())
        .await
        .unwrap();
    pending(&d).await;
    drop(socket);
    let s = wait_session(&d, ASKED_SESSION, |s| {
        s["pending"].as_array().unwrap().is_empty()
    })
    .await;
    assert_eq!(s["state"], "esperando");
    // The request is still open in opencode, so the plugin may send it again.
    let again = ask(&d, body);
    pending(&d).await;
    again.abort();
    d.stop().await;
}

/// Event from the fake server, through the real plugin and the real daemon, the
/// decision on the widget's route, and the reply back at the fake server.
#[tokio::test(flavor = "multi_thread")]
async fn opencode_flow_from_event_to_reply_through_the_real_daemon() {
    let d = Daemon::start("oc-flow", config(30)).await;
    let data = |fixture: &str| serde_json::from_str::<Value>(fixture).unwrap();
    let events = json!([
        data(fixture!("session.execution.started")),
        data(fixture!("permission.asked")),
    ]);
    let plugin = Plugin::start(
        "oc-flow-plugin",
        d.addr.port(),
        json!({ "streams": [events] }),
    )
    .await;
    assert_eq!(decide(&d, "approve").await, 200);
    let session = "ses_d698f4c2fffesMiyMRyvXUH9iY";
    plugin
        .wait_line(json!({ "reply": {
            "sessionID": session, "requestID": PER, "decision": "once",
        } }))
        .await;
    let s = wait_session(&d, ASKED_SESSION, |s| {
        s["pending"].as_array().unwrap().is_empty()
    })
    .await;
    assert_eq!(s["state"], "rodando");
    assert_eq!(s["cwd"], "/p/demo");
    assert_eq!(plugin.stop().await, "");
    d.stop().await;
}

fn started(session: &str) -> Value {
    json!({ "id": format!("evt_start_{session}"), "type": "session.execution.started",
            "data": { "sessionID": session } })
}

fn asked(id: &str, session: &str) -> Value {
    json!({ "id": format!("evt_{id}"), "type": "permission.asked",
            "data": { "id": id, "sessionID": session, "action": "shell",
                      "resources": [format!("touch {id}")], "save": ["touch *"] } })
}

/// Three directories in one server, so three plugin instances, and five
/// decisions: each reaches the server, from the instance that owns it.
#[tokio::test(flavor = "multi_thread")]
async fn decisions_reach_the_server_with_three_directories() {
    let d = Daemon::start("oc-dirs", config(30)).await;
    let asks = [
        ("per_1", "ses_a1", "approve", "once"),
        ("per_2", "ses_b1", "deny", "reject"),
        ("per_3", "ses_c1", "always", "always"),
        ("per_4", "ses_b2", "approve", "once"),
        ("per_5", "ses_c2", "deny", "reject"),
    ];
    let events: Vec<Value> = asks.iter().map(|(id, s, ..)| asked(id, s)).collect();
    let plugin = Plugin::start(
        "oc-dirs-plugin",
        d.addr.port(),
        json!({
            "instances": ["/a", "/b", "/c"],
            "sessions": { "ses_a1": "/a", "ses_b1": "/b", "ses_b2": "/b",
                          "ses_c1": "/c", "ses_c2": "/c" },
            "streams": [events],
        }),
    )
    .await;
    for (id, session, action, sent) in asks {
        let key = format!("opencode:{session}");
        let card = wait_session(&d, &key, |s| !s["pending"].as_array().unwrap().is_empty()).await;
        let request = card["pending"][0]["id"].as_str().unwrap();
        let (status, _) = d
            .call(
                "POST",
                &format!("/v1/requests/{request}/decision"),
                Some(&json!({ "action": action }).to_string()),
            )
            .await;
        assert_eq!(status, 200, "{id}");
        plugin
            .wait_line(json!({ "reply": {
                "sessionID": session, "requestID": id, "decision": sent,
            } }))
            .await;
    }
    assert_eq!(plugin.replies().await.len(), 5);
    let lines = plugin.lines.lock().await.clone();
    assert!(
        lines.iter().all(|l| l.get("refused").is_none()),
        "another instance tried to answer: {lines:?}"
    );
    assert_eq!(plugin.stop().await, "");
    d.stop().await;
}

/// A reply opencode refuses is logged, and the card keeps asking, without
/// buttons, until the terminal answers.
#[tokio::test(flavor = "multi_thread")]
async fn a_refused_reply_is_logged_and_the_card_keeps_asking() {
    let d = Daemon::start("oc-refused", config(30)).await;
    let plugin = Plugin::start(
        "oc-refused-plugin",
        d.addr.port(),
        json!({ "streams": [[asked("per_1", "ses_a")]], "refuse": true }),
    )
    .await;
    let key = "opencode:ses_a";
    let card = wait_session(&d, key, |s| !s["pending"].as_array().unwrap().is_empty()).await;
    let first = card["pending"][0]["id"].as_str().unwrap().to_string();
    let decision = format!("/v1/requests/{first}/decision");
    let approve = json!({ "action": "approve" }).to_string();
    assert_eq!(d.call("POST", &decision, Some(&approve)).await.0, 200);
    let card = wait_session(&d, key, |s| s["pending"][0]["can_decide"] == false).await;
    assert_eq!(card["state"], "pede_permissao");
    assert_eq!(card["pending"][0]["subject"], "touch per_1");
    assert_eq!(card["pending"][0]["can_always"], false);
    let again = card["pending"][0]["id"].as_str().unwrap();
    let decision = format!("/v1/requests/{again}/decision");
    for action in ["approve", "deny", "always"] {
        let body = json!({ "action": action }).to_string();
        assert_eq!(
            d.call("POST", &decision, Some(&body)).await.0,
            409,
            "{action} must be refused when there is no reply path"
        );
    }
    assert!(d
        .log_lines()
        .iter()
        .any(|line| line["source"] == "reply_failed"));

    let replied = json!({ "id": "evt_r", "type": "permission.replied",
        "data": { "sessionID": "ses_a", "requestID": "per_1", "reply": "once" } });
    assert_eq!(post(&d, &wrap(replied)).await, 202);
    let card = wait_session(&d, key, |s| s["pending"].as_array().unwrap().is_empty()).await;
    assert_eq!(card["state"], "rodando");
    plugin.stop().await;
    d.stop().await;
}

/// The QA case: interrupt with a request open. opencode sends no reply for it.
#[tokio::test(flavor = "multi_thread")]
async fn interrupting_with_an_open_request_cancels_it() {
    let d = Daemon::start("oc-interrupt", config(30)).await;
    post(&d, &wrap(started("ses_d698f4c2fffesMiyMRyvXUH9iY"))).await;
    let long = ask(&d, envelope(fixture!("permission.asked")));
    let card = pending(&d).await;
    let request = card["pending"][0]["id"].as_str().unwrap().to_string();
    let interrupted = envelope_of(
        fixture!("session.execution.interrupted"),
        "ses_d698f4c2fffesMiyMRyvXUH9iY",
    );
    assert_eq!(post(&d, &interrupted).await, 202);
    let (status, answer) = finished(long).await;
    assert_eq!((status, answer), (200, json!({ "decision": null })));
    let card = wait_session(&d, ASKED_SESSION, |s| {
        s["pending"].as_array().unwrap().is_empty()
    })
    .await;
    assert_eq!(card["state"], "terminou");
    let approve = json!({ "action": "approve" }).to_string();
    let decision = format!("/v1/requests/{request}/decision");
    assert_eq!(d.call("POST", &decision, Some(&approve)).await.0, 409);
    assert_eq!(session(&d, ASKED_SESSION).await["state"], "terminou");
    d.stop().await;
}

/// opencode has no doubled end, so every `Stop` without text notifies.
#[tokio::test(flavor = "multi_thread")]
async fn every_opencode_stop_without_text_notifies() {
    let d = Daemon::start("oc-every-end", config(30)).await;
    for (n, kind) in ["succeeded", "interrupted", "failed"]
        .into_iter()
        .enumerate()
    {
        let event = json!({ "id": format!("evt_{n}"), "type": format!("session.execution.{kind}"),
                            "data": { "sessionID": "ses_a" } });
        let body = json!({ "event": event, "directory": "/p/demo" }).to_string();
        assert_eq!(post(&d, &body).await, 202);
        let shown = d.wait_shown(n + 1, Duration::from_secs(5)).await;
        assert_eq!(shown[n].1.body, "Turno encerrado.", "{kind}");
    }
    d.stop().await;
}

/// The real 2.6.7 edit and MCP events: metadata reaches the card, empty input
/// keeps the buttons, and absent input with only `*` is terminal-only.
#[tokio::test(flavor = "multi_thread")]
async fn opencode_edit_and_mcp_arguments_reach_the_daemon() {
    let d = Daemon::start("oc-args", config(30)).await;
    let edit = include_str!("fixtures/agents/opencode/2.6.7/permission.asked.edit.json");
    let long = ask(&d, envelope(edit));
    let key = "opencode:ses_d481b0f81ffe7KS63trX0w643e";
    let card = wait_session(&d, key, |s| !s["pending"].as_array().unwrap().is_empty()).await;
    let p = &card["pending"][0];
    assert_eq!(p["tool"], "edit");
    assert_eq!(p["subject"], "work/file.txt (modified +1/-1)");
    assert_eq!(p["can_decide"], true);
    assert_eq!(p["can_approve"], true);
    let body = p["body"].as_str().unwrap();
    assert!(
        body.contains("@@ -1,1 +1,1 @@\\n-old line\\n+new line"),
        "{body}"
    );
    assert!(!body.contains("Index:"), "{body}");
    assert!(
        body.contains("Sempre permitir: edit em qualquer arquivo"),
        "{body}"
    );
    let req_id = p["id"].as_str().unwrap().to_string();
    let (status, _) = d
        .call(
            "POST",
            &format!("/v1/requests/{req_id}/decision"),
            Some(&json!({ "action": "approve" }).to_string()),
        )
        .await;
    assert_eq!(status, 200);
    finished(long).await;

    let mut mcp: Value = serde_json::from_str(include_str!(
        "fixtures/agents/opencode/2.6.7/permission.asked.mcp.json"
    ))
    .unwrap();
    mcp["data"]["metadata"]["input"] = json!({});
    mcp["data"]["sessionID"] = json!("ses_a");
    mcp["id"] = json!("evt_mcp");
    let long = ask(&d, wrap(mcp));
    let card = wait_session(&d, "opencode:ses_a", |s| {
        !s["pending"].as_array().unwrap().is_empty()
    })
    .await;
    let p = &card["pending"][0];
    assert_eq!(p["tool"], "demo_echo");
    assert_eq!(p["can_decide"], true);
    assert_eq!(p["can_approve"], true);
    assert_eq!(p["subject"], "sem argumentos");
    assert!(p["body"]
        .as_str()
        .unwrap()
        .contains("Sempre permitir: demo_echo com quaisquer argumentos"));
    long.abort();

    let mut absent: Value = serde_json::from_str(include_str!(
        "fixtures/agents/opencode/2.6.7/permission.asked.mcp.json"
    ))
    .unwrap();
    absent["data"].as_object_mut().unwrap().remove("metadata");
    absent["data"]["id"] = json!("per_mcp_absent");
    absent["data"]["sessionID"] = json!("ses_b");
    absent["id"] = json!("evt_mcp_absent");
    let long = ask(&d, wrap(absent));
    let card = wait_session(&d, "opencode:ses_b", |s| {
        !s["pending"].as_array().unwrap().is_empty()
    })
    .await;
    let p = &card["pending"][0];
    assert_eq!(p["can_decide"], true);
    assert_eq!(p["can_approve"], false);
    assert_eq!(p["can_always"], false);
    assert!(p["body"]
        .as_str()
        .unwrap()
        .contains("Para aprovar, responda no terminal."));
    long.abort();
    d.stop().await;
}

/// An edit event without the file patch says the content was not informed and
/// still lets the user deny, but refuses approve/always.
#[tokio::test(flavor = "multi_thread")]
async fn opencode_edit_without_patch_cannot_be_approved() {
    let d = Daemon::start("oc-no-patch", config(30)).await;
    let mut edit: Value = serde_json::from_str(include_str!(
        "fixtures/agents/opencode/2.6.7/permission.asked.edit.json"
    ))
    .unwrap();
    edit["data"].as_object_mut().unwrap().remove("metadata");
    edit["data"]["sessionID"] = json!("ses_a");
    edit["id"] = json!("evt_no_patch");
    let long = ask(&d, wrap(edit));
    let card = wait_session(&d, "opencode:ses_a", |s| {
        !s["pending"].as_array().unwrap().is_empty()
    })
    .await;
    let p = &card["pending"][0];
    assert_eq!(p["can_decide"], true);
    assert_eq!(p["can_approve"], false);
    assert_eq!(p["can_always"], false);
    let body = p["body"].as_str().unwrap();
    assert!(body.contains("Conteúdo não foi informado."), "{body}");
    assert!(
        body.contains("Para aprovar, responda no terminal."),
        "{body}"
    );
    assert!(!body.contains("Sempre permitir:"), "{body}");
    let req_id = p["id"].as_str().unwrap().to_string();
    let route = format!("/v1/requests/{req_id}/decision");
    let approve = json!({ "action": "approve" }).to_string();
    assert_eq!(d.call("POST", &route, Some(&approve)).await.0, 409);
    let deny = json!({ "action": "deny" }).to_string();
    assert_eq!(d.call("POST", &route, Some(&deny)).await.0, 200);
    assert_eq!(finished(long).await.1, json!({ "decision": "reject" }));
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn content_requests_deny_by_notification_and_post_but_never_approve() {
    let mut long: Value = serde_json::from_str(fixture!("permission.asked")).unwrap();
    long["data"]["action"] = json!("shell");
    long["data"]["resources"] = json!(["a".repeat(4001)]);
    long["data"]["sessionID"] = json!("ses_limit_long");
    let mut absent: Value = serde_json::from_str(include_str!(
        "fixtures/agents/opencode/2.6.7/permission.asked.mcp.json"
    ))
    .unwrap();
    absent["data"].as_object_mut().unwrap().remove("metadata");
    absent["data"]["sessionID"] = json!("ses_limit_absent");
    let mut no_patch: Value = serde_json::from_str(include_str!(
        "fixtures/agents/opencode/2.6.7/permission.asked.edit.json"
    ))
    .unwrap();
    no_patch["data"].as_object_mut().unwrap().remove("metadata");
    no_patch["data"]["sessionID"] = json!("ses_limit_nopatch");

    for (tag, session, event) in [
        ("long", "ses_limit_long", long),
        ("absent", "ses_limit_absent", absent),
        ("nopatch", "ses_limit_nopatch", no_patch),
    ] {
        let d = Daemon::start(&format!("oc-limit-{tag}"), config(30)).await;
        let key = format!("opencode:{session}");

        // Notification path: only Negar is offered; Approve/Always are ignored.
        let mut clicked = event.clone();
        clicked["id"] = json!(format!("evt_{tag}_click"));
        clicked["data"]["id"] = json!(format!("per_{tag}_click"));
        let long = ask(&d, wrap(clicked));
        let card = wait_session(&d, &key, |s| !s["pending"].as_array().unwrap().is_empty()).await;
        let p = &card["pending"][0];
        assert_eq!(p["can_decide"], true, "{tag}");
        assert_eq!(p["can_approve"], false, "{tag}");
        assert_eq!(p["can_always"], false, "{tag}");
        assert!(
            p["body"]
                .as_str()
                .unwrap()
                .contains("Para aprovar, responda no terminal."),
            "{tag}: {}",
            p["body"]
        );
        let shown = d.wait_shown(1, Duration::from_secs(2)).await;
        let labels: Vec<&str> = shown[0]
            .1
            .actions
            .iter()
            .map(|(_, label)| label.as_str())
            .collect();
        assert_eq!(labels, ["Negar"], "{tag}");
        d.fake.click(shown[0].0, "approve");
        d.fake.click(shown[0].0, "always");
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert!(!long.is_finished(), "{tag}: unoffered action resolved");
        d.fake.click(shown[0].0, "deny");
        let (status, answer) = finished(long).await;
        assert_eq!(status, 200, "{tag}");
        assert_eq!(answer, json!({ "decision": "reject" }), "{tag}");

        // POST path: Approve and Always are 409, Deny reaches the agent as reject.
        let mut posted = event.clone();
        posted["id"] = json!(format!("evt_{tag}_post"));
        posted["data"]["id"] = json!(format!("per_{tag}_post"));
        let long = ask(&d, wrap(posted));
        let card = wait_session(&d, &key, |s| !s["pending"].as_array().unwrap().is_empty()).await;
        let id = card["pending"][0]["id"].as_str().unwrap();
        let route = format!("/v1/requests/{id}/decision");
        for action in ["approve", "always"] {
            let body = json!({ "action": action }).to_string();
            assert_eq!(
                d.call("POST", &route, Some(&body)).await.0,
                409,
                "{tag}: {action}"
            );
        }
        assert_eq!(pending_count_for(&d, &key).await, 1, "{tag}");
        let deny = json!({ "action": "deny" }).to_string();
        assert_eq!(d.call("POST", &route, Some(&deny)).await.0, 200, "{tag}");
        let (status, answer) = finished(long).await;
        assert_eq!(status, 200, "{tag}");
        assert_eq!(answer, json!({ "decision": "reject" }), "{tag}");
        d.stop().await;
    }
}

async fn pending_count_for(d: &Daemon, key: &str) -> usize {
    session(d, key).await["pending"]
        .as_array()
        .map_or(0, Vec::len)
}
