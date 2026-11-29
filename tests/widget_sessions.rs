//! `POST /v1/sessions/{id}/open` and `/dismiss` (WID-40, WID-41).

mod common;

use common::*;
use serde_json::Value;
use std::time::Duration;

#[tokio::test(flavor = "multi_thread")]
async fn open_route_uses_focus_open_session() {
    let d = Daemon::start("open-route", config(30)).await;
    let (missing, _) = d.call("POST", "/v1/sessions/nope/open", None).await;
    assert_eq!(missing, 404);

    let (status, _) = d
        .call(
            "POST",
            "/v1/event",
            Some(&stop_event_json("s1", "/home/u/alpha", "fim")),
        )
        .await;
    assert_eq!(status, 202);
    let _ = d.wait_shown(1, Duration::from_secs(2)).await;
    let (status, _) = d.call("POST", "/v1/sessions/s1/open", None).await;
    assert_eq!(status, 202);
    let shown = d.wait_shown(2, Duration::from_secs(2)).await;
    assert!(
        shown
            .iter()
            .any(|(_, spec)| spec.body.contains("/home/u/alpha")),
        "open did not hand over the session directory: {shown:?}"
    );
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn dismiss_route_closes_status_notification() {
    let d = Daemon::start("dismiss-route", config(30)).await;
    let (missing, _) = d.call("POST", "/v1/sessions/nope/dismiss", None).await;
    assert_eq!(missing, 404);

    let (status, _) = d
        .call(
            "POST",
            "/v1/event",
            Some(&stop_event_json("s1", "/home/u/alpha", "fim")),
        )
        .await;
    assert_eq!(status, 202);
    let id = d.wait_shown(1, Duration::from_secs(2)).await[0].0;
    let (status, _) = d.call("POST", "/v1/sessions/s1/dismiss", None).await;
    assert_eq!(status, 200);
    let t = std::time::Instant::now();
    while !d.fake.closed().contains(&id) {
        assert!(
            t.elapsed() < Duration::from_secs(1),
            "status notification stayed open"
        );
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    let (_, raw) = d.call("GET", "/v1/sessions", None).await;
    let body: Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(body["sessions"][0]["state"], "dispensada");
    assert_eq!(body["sessions"][0]["id"], "s1");
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn dismiss_route_leaves_a_running_session() {
    let d = Daemon::start("dismiss-running", config(30)).await;
    let (status, _) = d
        .call(
            "POST",
            "/v1/event",
            Some(
                &serde_json::json!({
                    "session_id": "s1",
                    "cwd": "/home/u/alpha",
                    "hook_event": "UserPromptSubmit",
                })
                .to_string(),
            ),
        )
        .await;
    assert_eq!(status, 202);
    let (status, _) = d.call("POST", "/v1/sessions/s1/dismiss", None).await;
    assert_eq!(status, 200);
    let (_, raw) = d.call("GET", "/v1/sessions", None).await;
    let body: Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(body["sessions"][0]["state"], "rodando");
    assert_eq!(body["sessions"][0]["id"], "s1");
    d.stop().await;
}
