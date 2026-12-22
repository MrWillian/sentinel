//! `POST /v1/event` end to end with a `FakeNotifier` (P1 Terminou, P2 Log).

mod common;

use common::*;
use sentinel::protocol::SessionOrigin;
use serde_json::{json, Value};
use std::time::{Duration, Instant};

const WAITING: &str = "Claude is waiting for your input";

fn idle_event_json(session_id: &str, cwd: &str) -> String {
    json!({
        "session_id": session_id,
        "cwd": cwd,
        "hook_event": "Notification",
        "notification_type": "idle_prompt",
        "message": WAITING,
    })
    .to_string()
}

#[tokio::test(flavor = "multi_thread")]
async fn event_responds_202_before_notifying() {
    let d = Daemon::start("event202", config(30)).await;
    d.fake.set_delay(Duration::from_secs(1));
    let t = Instant::now();
    let (status, _) = d
        .call(
            "POST",
            "/v1/event",
            Some(&stop_event_json(
                "s1",
                "/p/beta",
                "Pronto, testes passando.",
            )),
        )
        .await;
    let answered = t.elapsed();
    assert_eq!(status, 202);
    assert!(answered < Duration::from_millis(500), "took {answered:?}");
    assert!(d.fake.shown().is_empty(), "notified before answering");

    let shown = d.wait_shown(1, Duration::from_secs(3)).await;
    assert_eq!(shown[0].1.title, "beta");
    assert_eq!(shown[0].1.body, "Pronto, testes passando.");
}

#[tokio::test(flavor = "multi_thread")]
async fn second_status_event_replaces_session_notification() {
    let d = Daemon::start("replace", config(30)).await;
    let (status, _) = d
        .call(
            "POST",
            "/v1/event",
            Some(&stop_event_json("s1", "/p/alpha", "Terminei.")),
        )
        .await;
    assert_eq!(status, 202);
    let first = d.wait_shown(1, Duration::from_secs(2)).await[0].clone();
    assert_eq!(first.1.replaces_id, None);

    d.call(
        "POST",
        "/v1/event",
        Some(&idle_event_json("s1", "/p/alpha")),
    )
    .await;
    let second = d.wait_shown(2, Duration::from_secs(2)).await[1].clone();
    assert_eq!(second.1.replaces_id, Some(first.0));
    assert_eq!(second.0, first.0);
    assert_eq!(second.1.body, WAITING);
    // One status notification on screen for the session.
    assert_eq!(d.fake.open(), vec![first.0]);

    // Another session gets its own notification.
    d.call(
        "POST",
        "/v1/event",
        Some(&stop_event_json("s2", "/p/beta", "Ok.")),
    )
    .await;
    let third = d.wait_shown(3, Duration::from_secs(2)).await[2].clone();
    assert_eq!(third.1.replaces_id, None);
    assert_ne!(third.0, first.0);
    assert_eq!(d.fake.open().len(), 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn dismiss_closes_status_notification() {
    let d = Daemon::start("dismiss", config(30)).await;
    d.call(
        "POST",
        "/v1/event",
        Some(&stop_event_json("s1", "/p/alpha", "Terminei.")),
    )
    .await;
    let id = d.wait_shown(1, Duration::from_secs(2)).await[0].0;
    let (_, before) = d.call("GET", "/v1/sessions", None).await;
    let log_before = d.log_lines();

    d.fake.click(id, "dismiss");
    let t = Instant::now();
    while !d.fake.closed().contains(&id) {
        assert!(t.elapsed() < Duration::from_secs(1), "not closed");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    tokio::time::sleep(Duration::from_millis(100)).await;

    // Nothing else happened: no new notification, same sessions, no new log line.
    assert!(d.fake.open().is_empty());
    assert_eq!(d.fake.shown().len(), 1);
    assert_eq!(d.fake.closed(), vec![id]);
    let (_, after) = d.call("GET", "/v1/sessions", None).await;
    assert_eq!(after, before);
    assert_eq!(d.log_lines(), log_before);
}

#[tokio::test(flavor = "multi_thread")]
async fn stop_without_message_uses_transcript_tail() {
    let d = Daemon::start("transcript", config(30)).await;
    std::fs::create_dir_all(&d.paths.home).unwrap();
    let path = d.paths.home.join("session.jsonl");
    let reply = format!("{}FIM", "x".repeat(300));
    let line = json!({
        "type": "assistant",
        "message": { "role": "assistant", "content": [{ "type": "text", "text": reply }] }
    });
    std::fs::write(&path, format!("{line}\n")).unwrap();
    let body = json!({
        "session_id": "s1",
        "cwd": "/p/alpha",
        "hook_event": "Stop",
        "transcript_path": path,
    })
    .to_string();
    d.call("POST", "/v1/event", Some(&body)).await;
    let spec = d.wait_shown(1, Duration::from_secs(2)).await[0].1.clone();
    assert_eq!(spec.body, format!("{}FIM", "x".repeat(197)));
    let labels: Vec<&str> = spec.actions.iter().map(|(_, l)| l.as_str()).collect();
    assert_eq!(labels, ["Abrir sessão", "Dispensar"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn event_appends_log_line() {
    let d = Daemon::start("eventlog", config(30)).await;
    d.call(
        "POST",
        "/v1/event",
        Some(&stop_event_json("s1", "/p/alpha", "Terminei.")),
    )
    .await;
    // A type that shows nothing is still logged.
    let other = json!({
        "session_id": "s2", "cwd": "/p/beta", "hook_event": "Notification",
        "notification_type": "permission_prompt", "message": "m",
    })
    .to_string();
    d.call("POST", "/v1/event", Some(&other)).await;
    let lines = d.log_lines();
    assert_eq!(lines.len(), 2);
    for (l, (session, event)) in lines.iter().zip([("s1", "Stop"), ("s2", "Notification")]) {
        assert_eq!(l["session_id"], session);
        assert_eq!(l["event"], event);
        assert!(!l["ts"].as_str().unwrap().is_empty());
        for key in ["tool", "decision", "source", "latency_ms"] {
            assert_eq!(l[key], Value::Null, "{key}");
        }
    }
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(d.fake.shown().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn owner_change_forgets_status_notification() {
    let d = Daemon::start("ownerstatus", config(30)).await;
    d.call(
        "POST",
        "/v1/event",
        Some(&stop_event_json("s1", "/p/alpha", "Terminei.")),
    )
    .await;
    let first = d.wait_shown(1, Duration::from_secs(2)).await[0].clone();
    assert_eq!(first.1.replaces_id, None);
    let t = Instant::now();
    while d.state.lock().await.status_notif("s1").is_none() {
        assert!(
            t.elapsed() < Duration::from_secs(1),
            "status notification not stored"
        );
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    d.fake.change_owner();
    let t = Instant::now();
    while d.state.lock().await.status_notif("s1").is_some() {
        assert!(
            t.elapsed() < Duration::from_secs(1),
            "status notification not forgotten"
        );
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    d.call(
        "POST",
        "/v1/event",
        Some(&idle_event_json("s1", "/p/alpha")),
    )
    .await;
    let second = d.wait_shown(2, Duration::from_secs(2)).await[1].clone();
    assert_eq!(second.1.replaces_id, None);
}

#[tokio::test(flavor = "multi_thread")]
async fn delayed_status_does_not_replace_after_owner_change() {
    let d = Daemon::start("ownerreplace", config(30)).await;
    d.call(
        "POST",
        "/v1/event",
        Some(&stop_event_json("s1", "/p/alpha", "Terminei.")),
    )
    .await;
    let first = d.wait_shown(1, Duration::from_secs(2)).await[0].clone();
    assert_eq!(first.0, 1);
    let t = Instant::now();
    while d.state.lock().await.status_notif("s1").is_none() {
        assert!(
            t.elapsed() < Duration::from_secs(1),
            "status notification not stored"
        );
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    d.fake.set_delay(Duration::from_millis(200));
    d.call(
        "POST",
        "/v1/event",
        Some(&idle_event_json("s1", "/p/alpha")),
    )
    .await;
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(d.fake.shown().len(), 1, "second show still in flight");
    d.fake.change_owner();
    let t = Instant::now();
    while d.state.lock().await.status_notif("s1").is_some() {
        assert!(
            t.elapsed() < Duration::from_secs(1),
            "status notification not forgotten"
        );
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    d.fake.set_delay(Duration::ZERO);
    d.call(
        "POST",
        "/v1/event",
        Some(&stop_event_json("s1", "/p/alpha", "Depois.")),
    )
    .await;
    let third = d.wait_shown(2, Duration::from_secs(2)).await[1].clone();
    assert_eq!(third.0, 1, "new server numbers from 1 again");
    let shown = d.wait_shown(3, Duration::from_secs(2)).await;
    let delayed = shown[2].clone();
    assert_ne!(
        delayed.0, third.0,
        "in-flight Notify must not reuse the new server's id"
    );
    assert!(
        d.fake.open().contains(&third.0),
        "stale replaces_id must not overwrite the post-restart status notification"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn no_reply_stop_clears_the_snippet_and_does_not_notify() {
    let d = Daemon::start("noreply", config(30)).await;
    std::fs::create_dir_all(&d.paths.home).unwrap();
    let path = d.paths.home.join("session.jsonl");
    let line = json!({
        "type": "assistant",
        "message": { "role": "assistant", "content": [{ "type": "text", "text": "\nNO_REPLY\n" }] }
    });
    std::fs::write(&path, format!("{line}\n")).unwrap();
    let from_transcript = json!({
        "session_id": "s2",
        "cwd": "/p/beta",
        "hook_event": "Stop",
        "transcript_path": path,
    })
    .to_string();

    for (session, silent) in [
        ("s1", stop_event_json("s1", "/p/alpha", " NO_REPLY\n")),
        ("s2", from_transcript),
    ] {
        // A waiting message leaves a snippet the silent reply must clear.
        let shown = d.fake.shown().len();
        d.call("POST", "/v1/event", Some(&idle_event_json(session, "/p/x")))
            .await;
        d.wait_shown(shown + 1, Duration::from_secs(2)).await;
        assert_eq!(field_of(&d, session, "snippet").await, json!(WAITING));

        d.call("POST", "/v1/event", Some(&silent)).await;
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert_eq!(
            field_of(&d, session, "snippet").await,
            Value::Null,
            "{session}"
        );
        assert_eq!(
            field_of(&d, session, "state").await,
            "terminou",
            "{session}"
        );
        assert_eq!(d.fake.shown().len(), shown + 1, "{session}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn silent_stop_closes_the_previous_status_notification() {
    let d = Daemon::start("noreply-close", config(30)).await;
    // Previous Stop on screen: the silent reply closes it and shows nothing.
    d.call(
        "POST",
        "/v1/event",
        Some(&stop_event_json("s1", "/p/alpha", "Terminei.")),
    )
    .await;
    let id = d.wait_shown(1, Duration::from_secs(2)).await[0].0;
    d.call(
        "POST",
        "/v1/event",
        Some(&stop_event_json("s1", "/p/alpha", " NO_REPLY ")),
    )
    .await;
    wait_closed(&d, id).await;
    assert!(d.fake.open().is_empty());
    assert_eq!(d.fake.shown().len(), 1);

    // The next normal reply is a new notification, not a replacement.
    d.call(
        "POST",
        "/v1/event",
        Some(&stop_event_json("s1", "/p/alpha", "Voltei.")),
    )
    .await;
    let again = d.wait_shown(2, Duration::from_secs(2)).await[1].clone();
    assert_eq!(again.1.replaces_id, None);
    assert_eq!(again.1.body, "Voltei.");

    // A waiting notification is closed too.
    d.call("POST", "/v1/event", Some(&idle_event_json("s2", "/p/beta")))
        .await;
    let waiting = d.wait_shown(3, Duration::from_secs(2)).await[2].0;
    d.call(
        "POST",
        "/v1/event",
        Some(&stop_event_json("s2", "/p/beta", "NO_REPLY")),
    )
    .await;
    wait_closed(&d, waiting).await;
    // Other sessions keep theirs.
    assert_eq!(d.fake.open(), vec![again.0]);
}

#[tokio::test(flavor = "multi_thread")]
async fn silent_stop_without_previous_notification_closes_nothing() {
    let d = Daemon::start("noreply-none", config(30)).await;
    d.call(
        "POST",
        "/v1/event",
        Some(&stop_event_json("s1", "/p/alpha", "NO_REPLY")),
    )
    .await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(d.fake.shown().is_empty());
    assert!(d.fake.closed().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn silent_stop_from_the_transcript_closes_the_previous_notification() {
    let d = Daemon::start("noreply-transcript", config(30)).await;
    std::fs::create_dir_all(&d.paths.home).unwrap();
    let path = d.paths.home.join("session.jsonl");
    let line = json!({
        "type": "assistant",
        "message": { "role": "assistant", "content": [{ "type": "text", "text": "NO_REPLY" }] }
    });
    std::fs::write(&path, format!("{line}\n")).unwrap();
    d.call(
        "POST",
        "/v1/event",
        Some(&idle_event_json("s1", "/p/alpha")),
    )
    .await;
    let id = d.wait_shown(1, Duration::from_secs(2)).await[0].0;
    let body = json!({
        "session_id": "s1",
        "cwd": "/p/alpha",
        "hook_event": "Stop",
        "transcript_path": path,
    })
    .to_string();
    d.call("POST", "/v1/event", Some(&body)).await;
    wait_closed(&d, id).await;
    assert_eq!(d.fake.shown().len(), 1);
}

async fn wait_closed(d: &Daemon, id: u32) {
    let t = Instant::now();
    while !d.fake.closed().contains(&id) {
        assert!(t.elapsed() < Duration::from_secs(2), "{id} not closed");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

async fn field_of(d: &Daemon, session_id: &str, field: &str) -> Value {
    let (_, body) = d.call("GET", "/v1/sessions", None).await;
    let body: Value = serde_json::from_str(&body).unwrap();
    let sessions = body["sessions"].as_array().unwrap();
    let session = sessions.iter().find(|s| s["id"] == session_id).unwrap();
    session[field].clone()
}

async fn stored_origin(d: &Daemon, session_id: &str) -> Option<SessionOrigin> {
    d.state.lock().await.origin_of(session_id).cloned()
}

fn event_with(session_id: &str, extra: Value) -> String {
    let mut body = json!({
        "session_id": session_id,
        "cwd": "/p/alpha",
        "hook_event": "UserPromptSubmit",
    });
    for (key, value) in extra.as_object().unwrap() {
        body[key] = value.clone();
    }
    body.to_string()
}

#[tokio::test(flavor = "multi_thread")]
async fn an_event_replaces_the_session_origin() {
    let d = Daemon::start("event-origin", config(30)).await;
    let first = SessionOrigin {
        kind: "orca".into(),
        id: Some("repo::/one".into()),
        target: Some("1:2".into()),
    };
    let second = SessionOrigin {
        kind: "orca".into(),
        id: Some("repo::/two".into()),
        target: None,
    };
    let body = event_with(
        "s1",
        json!({
            "claude_pid": 123,
            "origin": {"kind": "orca", "id": "repo::/one", "target": "1:2"},
        }),
    );
    assert_eq!(d.call("POST", "/v1/event", Some(&body)).await.0, 202);
    assert_eq!(stored_origin(&d, "s1").await, Some(first.clone()));

    let body = event_with(
        "s1",
        json!({
            "claude_pid": 123,
            "origin": {"kind": "orca", "id": "repo::/two"},
        }),
    );
    assert_eq!(d.call("POST", "/v1/event", Some(&body)).await.0, 202);
    assert_eq!(stored_origin(&d, "s1").await, Some(second));

    let body = event_with("s1", json!({ "claude_pid": 123 }));
    assert_eq!(d.call("POST", "/v1/event", Some(&body)).await.0, 202);
    assert_eq!(stored_origin(&d, "s1").await, None);

    let body = event_with(
        "s1",
        json!({
            "claude_pid": 123,
            "origin": {"kind": "orca", "id": "repo::/one", "target": "1:2"},
        }),
    );
    assert_eq!(d.call("POST", "/v1/event", Some(&body)).await.0, 202);
    let body = event_with("s1", json!({}));
    assert_eq!(d.call("POST", "/v1/event", Some(&body)).await.0, 202);
    assert_eq!(stored_origin(&d, "s1").await, Some(first));

    let body = event_with(
        "c1",
        json!({
            "agent": "cursor",
            "agent_pid": 222,
            "origin": {"kind": "orca"},
        }),
    );
    assert_eq!(d.call("POST", "/v1/event", Some(&body)).await.0, 202);
    assert_eq!(stored_origin(&d, "c1").await, None);
    assert_eq!(
        stored_origin(&d, "cursor:c1").await,
        Some(SessionOrigin {
            kind: "orca".into(),
            id: None,
            target: None,
        })
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn an_event_with_an_invalid_origin_is_answered_as_without_one() {
    let d = Daemon::start("event-invalid-origin", config(30)).await;
    let invalid = [
        json!({"kind": "vscode"}),
        json!({"kind": "orca", "id": "a".repeat(513)}),
        json!({"kind": "orca", "id": "a\nb"}),
        json!({"kind": "orca", "target": "Z"}),
    ];
    for (index, origin) in invalid.into_iter().enumerate() {
        let session = format!("s{index}");
        let seed = event_with(
            &session,
            json!({
                "claude_pid": 123,
                "origin": {"kind": "orca", "id": "repo::/seed"},
            }),
        );
        assert_eq!(d.call("POST", "/v1/event", Some(&seed)).await.0, 202);
        assert!(stored_origin(&d, &session).await.is_some());

        let body = event_with(&session, json!({ "claude_pid": 123, "origin": origin }));
        let (status, raw) = d.call("POST", "/v1/event", Some(&body)).await;
        assert_eq!((status, raw.as_str()), (202, ""), "{origin}");
        assert_eq!(stored_origin(&d, &session).await, None, "{origin}");
        let st = d.state.lock().await;
        let snapshot = st.snapshot();
        let listed = snapshot
            .sessions
            .iter()
            .find(|s| s.id == session)
            .expect("event still creates the session");
        assert_eq!(listed.last_event, "UserPromptSubmit");
        assert_eq!(listed.state, "rodando");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn origin_is_not_logged_or_listed() {
    let d = Daemon::start("event-origin-secret", config(30)).await;
    let origin = SessionOrigin {
        kind: "orca".into(),
        id: Some("secret-worktree-id".into()),
        target: Some("ab:cd".into()),
    };
    let body = json!({
        "session_id": "s1",
        "cwd": "/p/alpha",
        "hook_event": "Stop",
        "last_assistant_message": "Terminei.",
        "claude_pid": 123,
        "origin": {"kind": "orca", "id": "secret-worktree-id", "target": "ab:cd"},
    })
    .to_string();
    assert_eq!(d.call("POST", "/v1/event", Some(&body)).await.0, 202);
    assert_eq!(stored_origin(&d, "s1").await, Some(origin));

    let raw_log = std::fs::read_to_string(d.paths.events_file()).unwrap();
    assert_eq!(d.log_lines().len(), 1);
    assert!(!raw_log.contains("origin"), "{raw_log}");
    assert!(!raw_log.contains("secret-worktree-id"), "{raw_log}");
    assert!(!raw_log.contains("ab:cd"), "{raw_log}");

    let (_, listed) = d.call("GET", "/v1/sessions", None).await;
    assert!(!listed.contains("origin"), "{listed}");
    assert!(!listed.contains("secret-worktree-id"), "{listed}");
    assert!(!listed.contains("ab:cd"), "{listed}");
}
