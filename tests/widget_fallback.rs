//! Notification fallback when no stream client is connected (WID-19 to WID-22, WID-33).

mod common;

use common::*;
use serde_json::Value;
use std::time::{Duration, Instant};

#[tokio::test(flavor = "multi_thread")]
async fn connected_widget_suppresses_notification() {
    let d = Daemon::start("quiet-hold", config(30)).await;
    let mut sse = SseClient::open(d.addr).await;
    let _ = sse.next_event(Duration::from_secs(2)).await;
    let addr = d.addr;
    let req = tokio::spawn(async move {
        http(
            addr,
            "POST",
            "/v1/permission",
            Some(&format!("Bearer {TOKEN}")),
            Some(&permission_json("s1", "/p/a", "ls", true)),
        )
        .await
    });
    let _ = wait_pending(&d).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(
        d.fake.shown().is_empty(),
        "show while a widget is connected: {:?}",
        d.fake.shown()
    );
    drop(sse);
    let id = d.wait_shown(1, Duration::from_secs(2)).await[0].0;
    d.fake.click(id, "deny");
    req.await.unwrap();
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn last_client_leaving_shows_pending_notification() {
    let d = Daemon::start("quiet-last", config(30)).await;
    let mut first = SseClient::open(d.addr).await;
    let mut second = SseClient::open(d.addr).await;
    let _ = first.next_event(Duration::from_secs(2)).await;
    let _ = second.next_event(Duration::from_secs(2)).await;
    let addr = d.addr;
    let req = tokio::spawn(async move {
        http(
            addr,
            "POST",
            "/v1/permission",
            Some(&format!("Bearer {TOKEN}")),
            Some(&permission_json("s1", "/p/a", "ls", true)),
        )
        .await
    });
    let _ = wait_pending(&d).await;
    drop(first);
    tokio::time::sleep(Duration::from_millis(150)).await;
    assert!(
        d.fake.shown().is_empty(),
        "show while one widget is still connected"
    );
    drop(second);
    let id = d.wait_shown(1, Duration::from_secs(2)).await[0].0;
    d.fake.click(id, "approve");
    let (status, raw) = req.await.unwrap();
    assert_eq!(status, 200);
    assert_eq!(
        serde_json::from_str::<Value>(&raw).unwrap()["decision"],
        "allow"
    );
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn no_widget_shows_notification_as_before() {
    let d = Daemon::start("no-widget", config(30)).await;
    let addr = d.addr;
    let req = tokio::spawn(async move {
        http(
            addr,
            "POST",
            "/v1/permission",
            Some(&format!("Bearer {TOKEN}")),
            Some(&permission_json("s1", "/p/a", "ls", true)),
        )
        .await
    });
    let id = d.wait_shown(1, Duration::from_secs(2)).await[0].0;
    d.fake.click(id, "deny");
    let (status, raw) = req.await.unwrap();
    assert_eq!(status, 200);
    assert_eq!(
        serde_json::from_str::<Value>(&raw).unwrap()["decision"],
        "deny"
    );
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn late_fallback_keeps_arrival_deadline() {
    let d = Daemon::start("quiet-late", config(2)).await;
    let mut sse = SseClient::open(d.addr).await;
    let _ = sse.next_event(Duration::from_secs(2)).await;
    let started = Instant::now();
    let addr = d.addr;
    let req = tokio::spawn(async move {
        http(
            addr,
            "POST",
            "/v1/permission",
            Some(&format!("Bearer {TOKEN}")),
            Some(&permission_json("s1", "/p/a", "ls", false)),
        )
        .await
    });
    let _ = wait_pending(&d).await;
    tokio::time::sleep(Duration::from_millis(1200)).await;
    assert!(d.fake.shown().is_empty(), "show before the widget left");
    let left = Instant::now();
    drop(sse);
    let _ = d.wait_shown(1, Duration::from_secs(2)).await;
    let (status, raw) = req.await.unwrap();
    assert_eq!(status, 200);
    assert!(serde_json::from_str::<Value>(&raw).unwrap()["decision"].is_null());
    assert!(
        started.elapsed() < Duration::from_millis(2600),
        "deadline restarted: {:?}",
        started.elapsed()
    );
    assert!(
        left.elapsed() < Duration::from_millis(1200),
        "waited a fresh timeout after show: {:?}",
        left.elapsed()
    );
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn quiet_shutdown_answers_null_decision() {
    let d = Daemon::start("quiet-stop", config(30)).await;
    let mut sse = SseClient::open(d.addr).await;
    let _ = sse.next_event(Duration::from_secs(2)).await;
    let addr = d.addr;
    let req = tokio::spawn(async move {
        http(
            addr,
            "POST",
            "/v1/permission",
            Some(&format!("Bearer {TOKEN}")),
            Some(&permission_json("s1", "/p/a", "ls", true)),
        )
        .await
    });
    let _ = wait_pending(&d).await;
    assert!(d.fake.shown().is_empty());
    drop(d);
    let (status, raw) = tokio::time::timeout(Duration::from_secs(2), req)
        .await
        .expect("shutdown did not answer")
        .unwrap();
    assert_eq!(status, 200);
    assert!(serde_json::from_str::<Value>(&raw).unwrap()["decision"].is_null());
    drop(sse);
}

async fn wait_pending(d: &Daemon) -> String {
    let started = Instant::now();
    loop {
        let (_, raw) = d.call("GET", "/v1/sessions", None).await;
        let v: Value = serde_json::from_str(&raw).unwrap();
        if let Some(id) = v["sessions"]
            .get(0)
            .and_then(|s| s["pending"].get(0))
            .and_then(|p| p["id"].as_str())
        {
            return id.to_string();
        }
        assert!(
            started.elapsed() < Duration::from_millis(500),
            "pending did not appear"
        );
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}
