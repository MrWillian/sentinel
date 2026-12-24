//! opencode: the plugin's route, the request cycle and the reply (P1 opencode).

mod common;

use common::*;
use serde_json::{json, Value};
use std::time::{Duration, Instant};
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
    let (status, _) = d.call("POST", "/v1/agents/grok/event", Some("{}")).await;
    assert_eq!(status, 400);
    assert!(integrations(&d)
        .await
        .iter()
        .any(|n| n["agent"] == "desconhecido"));
    d.stop().await;
}
