//! `GET /v1/stream` (WID-07, WID-08, WID-15, WID-25, WID-26, WID-32).

mod common;

use common::*;
use sentinel::config::Config;
use sentinel::daemon::server::bind;
use serde_json::Value;
use std::net::{IpAddr, Ipv4Addr};
use std::time::{Duration, Instant};
use tokio::io::AsyncWriteExt;
use tokio::net::TcpStream;

#[tokio::test]
async fn daemon_listens_on_loopback_only() {
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let listener = bind(&Config {
        port,
        ..Config::default()
    })
    .await
    .unwrap();
    let addr = listener.local_addr().unwrap();
    assert_eq!(addr.ip(), IpAddr::V4(Ipv4Addr::LOCALHOST));
    assert_eq!(addr.port(), port);
}

#[tokio::test(flavor = "multi_thread")]
async fn stream_and_decision_require_token() {
    let d = Daemon::start("stream-auth", config(30)).await;
    for (method, path) in [("GET", "/v1/stream"), ("POST", "/v1/requests/r-1/decision")] {
        let (status, _) = http(d.addr, method, path, None, Some(r#"{"action":"deny"}"#)).await;
        assert_eq!(status, 401, "{method} {path}");
        let wrong = format!("Bearer {}", "ab".repeat(32));
        let (status, _) = http(
            d.addr,
            method,
            path,
            Some(&wrong),
            Some(r#"{"action":"deny"}"#),
        )
        .await;
        assert_eq!(status, 401, "wrong token {method} {path}");
    }
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn stream_starts_with_snapshot() {
    let d = Daemon::start("stream-snap", config(30)).await;
    let (status, _) = d
        .call(
            "POST",
            "/v1/event",
            Some(&stop_event_json("s1", "/home/u/alpha", "fim")),
        )
        .await;
    assert_eq!(status, 202);
    let (status, sessions) = d.call("GET", "/v1/sessions", None).await;
    assert_eq!(status, 200);
    let mut sse = SseClient::open(d.addr).await;
    let first = sse.next_event(Duration::from_secs(2)).await;
    assert_eq!(first.event, "snapshot");
    let snap: Value = serde_json::from_str(&first.data).unwrap();
    let listed: Value = serde_json::from_str(&sessions).unwrap();
    assert_eq!(snap, listed);
    assert_eq!(snap["sessions"][0]["id"], "s1");
    drop(sse);
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn stream_sends_new_request_within_500ms() {
    let d = Daemon::start("stream-req", config(30)).await;
    let mut sse = SseClient::open(d.addr).await;
    let first = sse.next_event(Duration::from_secs(2)).await;
    assert_eq!(first.event, "snapshot");
    let snap: Value = serde_json::from_str(&first.data).unwrap();
    assert_eq!(snap["sessions"].as_array().unwrap().len(), 0);

    let addr = d.addr;
    let started = Instant::now();
    let req = tokio::spawn(async move {
        http(
            addr,
            "POST",
            "/v1/permission",
            Some(&format!("Bearer {TOKEN}")),
            Some(&permission_json("s1", "/home/u/alpha", "ls", true)),
        )
        .await
    });
    let event = next_request(&mut sse, Duration::from_millis(500)).await;
    assert!(
        started.elapsed() < Duration::from_millis(500),
        "request event took {:?}",
        started.elapsed()
    );
    assert_eq!(event["status"], "pending");
    assert_eq!(event["session_id"], "s1");
    assert_eq!(event["tool"], "Bash");
    assert!(event["id"].as_str().unwrap().starts_with("r-"));
    assert!(!event["title"].as_str().unwrap().is_empty());
    assert!(!event["body"].as_str().unwrap().is_empty());
    assert!(d.fake.shown().is_empty(), "show while the stream is open");
    let (status, body) = d
        .call(
            "POST",
            &format!("/v1/requests/{}/decision", event["id"].as_str().unwrap()),
            Some(r#"{"action":"deny"}"#),
        )
        .await;
    assert_eq!(status, 200, "{body}");
    req.await.unwrap();
    drop(sse);
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn stream_sends_gone_for_expired_session() {
    let d = Daemon::start("stream-gone", config(30)).await;
    let mut sse = SseClient::open(d.addr).await;
    let first = sse.next_event(Duration::from_secs(2)).await;
    assert_eq!(first.event, "snapshot");
    let (status, _) = d
        .call(
            "POST",
            "/v1/event",
            Some(&stop_event_json("idle", "/home/u/idle", "fim")),
        )
        .await;
    assert_eq!(status, 202);
    let arrived = next_named(&mut sse, "session", Duration::from_millis(500)).await;
    assert_eq!(arrived["id"], "idle");
    assert!(arrived.get("status").is_none());

    d.state
        .lock()
        .await
        .expire(Instant::now() + Duration::from_secs(61 * 60));
    let gone = next_named(&mut sse, "session", Duration::from_millis(500)).await;
    assert_eq!(gone["id"], "idle");
    assert_eq!(gone["status"], "gone");
    drop(sse);
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn stream_reports_resolution_from_any_path() {
    notification_resolves().await;
    disconnect_resolves().await;
    timeout_resolves().await;
}

async fn notification_resolves() {
    let d = Daemon::start("stream-click", config(30)).await;
    let mut sse = SseClient::open(d.addr).await;
    assert_eq!(
        sse.next_event(Duration::from_secs(2)).await.event,
        "snapshot"
    );
    let addr = d.addr;
    let req = tokio::spawn(async move {
        http(
            addr,
            "POST",
            "/v1/permission",
            Some(&format!("Bearer {TOKEN}")),
            Some(&permission_json("click", "/p/a", "ls", true)),
        )
        .await
    });
    let pending = next_request(&mut sse, Duration::from_millis(500)).await;
    assert_eq!(pending["status"], "pending");
    drop(sse);
    let id = d.wait_shown(1, Duration::from_secs(2)).await[0].0;
    let mut sse = SseClient::open(d.addr).await;
    assert_eq!(
        sse.next_event(Duration::from_secs(2)).await.event,
        "snapshot"
    );
    d.fake.click(id, "deny");
    let resolved = next_request(&mut sse, Duration::from_secs(2)).await;
    assert_eq!(resolved["status"], "resolved");
    assert_eq!(resolved["id"], pending["id"]);
    assert_eq!(resolved["title"], pending["title"]);
    req.await.unwrap();
    drop(sse);
    d.stop().await;
}

async fn disconnect_resolves() {
    let d = Daemon::start("stream-drop", config(30)).await;
    let mut sse = SseClient::open(d.addr).await;
    assert_eq!(
        sse.next_event(Duration::from_secs(2)).await.event,
        "snapshot"
    );
    let mut conn = TcpStream::connect(d.addr).await.unwrap();
    let body = permission_json("drop", "/p/a", "ls", true);
    let auth = format!("Bearer {TOKEN}");
    conn.write_all(request_text("POST", "/v1/permission", Some(&auth), Some(&body)).as_bytes())
        .await
        .unwrap();
    let pending = next_request(&mut sse, Duration::from_millis(500)).await;
    assert_eq!(pending["status"], "pending");
    drop(conn);
    let resolved = next_request(&mut sse, Duration::from_secs(2)).await;
    assert_eq!(resolved["status"], "resolved");
    assert_eq!(resolved["id"], pending["id"]);
    drop(sse);
    d.stop().await;
}

async fn timeout_resolves() {
    let d = Daemon::start("stream-time", config(1)).await;
    let mut sse = SseClient::open(d.addr).await;
    assert_eq!(
        sse.next_event(Duration::from_secs(2)).await.event,
        "snapshot"
    );
    let addr = d.addr;
    let req = tokio::spawn(async move {
        http(
            addr,
            "POST",
            "/v1/permission",
            Some(&format!("Bearer {TOKEN}")),
            Some(&permission_json("slow", "/p/a", "ls", false)),
        )
        .await
    });
    let pending = next_request(&mut sse, Duration::from_millis(500)).await;
    assert_eq!(pending["status"], "pending");
    let resolved = next_request(&mut sse, Duration::from_secs(3)).await;
    assert_eq!(resolved["status"], "resolved");
    assert_eq!(resolved["id"], pending["id"]);
    assert_eq!(resolved["title"], pending["title"]);
    req.await.unwrap();
    drop(sse);
    d.stop().await;
}

/// A daemon must be able to stop while a widget keeps `GET /v1/stream` open:
/// otherwise `SIGTERM` waits on the stream forever, the process stays up and the
/// widget never sees the daemon leave, so its dot never turns to `Daemon parado`.
#[tokio::test(flavor = "multi_thread")]
async fn daemon_stops_with_an_open_stream() {
    let d = Daemon::start("stream-stop", config(30)).await;
    let mut sse = SseClient::open(d.addr).await;
    let first = sse.next_event(Duration::from_secs(2)).await;
    assert_eq!(first.event, "snapshot");
    tokio::time::timeout(Duration::from_secs(5), d.stop())
        .await
        .expect("serve did not return while a stream was open");
    // The server closed the stream: the widget reads end-of-stream and reports Down.
    assert!(sse.read_to_end(Duration::from_secs(2)).await);
}

async fn next_request(sse: &mut SseClient, within: Duration) -> Value {
    let event = next_named(sse, "request", within).await;
    assert!(event["id"].is_string(), "{event}");
    event
}

async fn next_named(sse: &mut SseClient, name: &str, within: Duration) -> Value {
    let deadline = Instant::now() + within;
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        assert!(!left.is_zero(), "no {name} event within {within:?}");
        let msg = sse.next_event(left).await;
        if msg.event == name {
            return serde_json::from_str(&msg.data).unwrap();
        }
    }
}
