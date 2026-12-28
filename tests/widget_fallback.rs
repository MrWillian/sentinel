//! Notification fallback when no stream client is connected (WID-19 to WID-22, WID-33).

mod common;

use common::*;
use serde_json::Value;
use std::time::{Duration, Instant};

#[tokio::test(flavor = "multi_thread")]
async fn connected_widget_suppresses_notification() {
    let (d, _acker) = quiet_daemon("quiet-hold", config(30)).await;
    let mut sse = SseClient::open(d.addr).await;
    let _ = sse.next_event(Duration::from_secs(5)).await;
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
    let id = wait_pending(&d).await;
    let (status, body) = d
        .call("POST", &format!("/v1/requests/{id}/seen"), None)
        .await;
    assert_eq!(status, 200, "{body}");
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(
        d.fake.shown().is_empty(),
        "show while a widget is connected: {:?}",
        d.fake.shown()
    );
    drop(sse);
    let id = d.wait_shown(1, Duration::from_secs(5)).await[0].0;
    d.fake.click(id, "deny");
    req.await.unwrap();
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn last_client_leaving_shows_pending_notification() {
    let (d, _acker) = quiet_daemon("quiet-last", config(30)).await;
    let mut first = SseClient::open(d.addr).await;
    let mut second = SseClient::open(d.addr).await;
    let _ = first.next_event(Duration::from_secs(5)).await;
    let _ = second.next_event(Duration::from_secs(5)).await;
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
    let id = wait_pending(&d).await;
    let (status, body) = d
        .call("POST", &format!("/v1/requests/{id}/seen"), None)
        .await;
    assert_eq!(status, 200, "{body}");
    drop(first);
    tokio::time::sleep(Duration::from_millis(150)).await;
    assert!(
        d.fake.shown().is_empty(),
        "show while one widget is still connected"
    );
    drop(second);
    let id = d.wait_shown(1, Duration::from_secs(5)).await[0].0;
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
async fn last_client_leaving_shows_each_pending_request() {
    let (d, _acker) = quiet_daemon("quiet-two", config(30)).await;
    let mut sse = SseClient::open(d.addr).await;
    let _ = sse.next_event(Duration::from_secs(5)).await;
    let addr = d.addr;
    let first = tokio::spawn(async move {
        http(
            addr,
            "POST",
            "/v1/permission",
            Some(&format!("Bearer {TOKEN}")),
            Some(&permission_json("s1", "/p/a", "ls", true)),
        )
        .await
    });
    let addr = d.addr;
    let second = tokio::spawn(async move {
        http(
            addr,
            "POST",
            "/v1/permission",
            Some(&format!("Bearer {TOKEN}")),
            Some(&permission_json("s2", "/p/b", "pwd", true)),
        )
        .await
    });
    let started = Instant::now();
    loop {
        let (_, raw) = d.call("GET", "/v1/sessions", None).await;
        let v: Value = serde_json::from_str(&raw).unwrap();
        let pending = v["sessions"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|s| !s["pending"].as_array().unwrap().is_empty())
            .count();
        if pending == 2 {
            break;
        }
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "both pending requests did not appear"
        );
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    let (_, raw) = d.call("GET", "/v1/sessions", None).await;
    let listed: Value = serde_json::from_str(&raw).unwrap();
    for session in listed["sessions"].as_array().unwrap() {
        for pending in session["pending"].as_array().unwrap() {
            let id = pending["id"].as_str().unwrap();
            let (status, body) = d
                .call("POST", &format!("/v1/requests/{id}/seen"), None)
                .await;
            assert_eq!(status, 200, "{body}");
        }
    }
    assert!(
        d.fake.shown().is_empty(),
        "show while the widget is connected"
    );
    drop(sse);
    let shown = d.wait_shown(2, Duration::from_secs(5)).await;
    assert_eq!(shown.len(), 2, "one show per pending request: {shown:?}");
    d.fake.click(shown[0].0, "deny");
    d.fake.click(shown[1].0, "deny");
    first.await.unwrap();
    second.await.unwrap();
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
    let id = d.wait_shown(1, Duration::from_secs(5)).await[0].0;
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
    let (d, _acker) = quiet_daemon("quiet-late", config(2)).await;
    let mut sse = SseClient::open(d.addr).await;
    let _ = sse.next_event(Duration::from_secs(5)).await;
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
    let id = wait_pending(&d).await;
    let (status, body) = d
        .call("POST", &format!("/v1/requests/{id}/seen"), None)
        .await;
    assert_eq!(status, 200, "{body}");
    tokio::time::sleep(Duration::from_millis(1200)).await;
    assert!(d.fake.shown().is_empty(), "show before the widget left");
    let left = Instant::now();
    drop(sse);
    let _ = d.wait_shown(1, Duration::from_secs(5)).await;
    let (status, raw) = req.await.unwrap();
    assert_eq!(status, 200);
    assert!(serde_json::from_str::<Value>(&raw).unwrap()["decision"].is_null());
    // The deadline that matters counts from the daemon's arrival, not from this
    // task spawning the POST: between `tokio::spawn` and the handler running the
    // request sits in the queue, and under a loaded suite that delay alone once
    // pushed a test-clock reading past 2600 ms while the daemon kept its own
    // deadline. `latency_ms` is the daemon's clock (arrival → resolution), so it
    // is immune to that enqueue delay and still proves the deadline: a timeout
    // from arrival lands at ~timeout_secs, while one restarted at the late show
    // (1200 ms later) would land at ~timeout_secs + 1200.
    let line = d
        .log_lines()
        .into_iter()
        .find(|l| l["session_id"] == "s1" && l["event"] == "PermissionRequest")
        .expect("no permission line for s1");
    assert_eq!(line["source"], "timeout", "{line}");
    let latency = line["latency_ms"].as_u64().expect("latency_ms") as u128;
    assert!(
        latency >= 2000,
        "answered before the arrival deadline: {latency} ms"
    );
    assert!(
        latency < 2600,
        "deadline restarted: resolved {latency} ms after arrival, not the ~2000 ms timeout"
    );
    // After the last client left, the banner shows on the arrival deadline, not
    // a fresh 2000 ms: the wait is the remainder of that deadline (a few hundred
    // ms), never a new timeout. The daemon-side `latency_ms` above already makes
    // a restart impossible, so this is only the user-visible side of it.
    assert!(
        left.elapsed() < Duration::from_millis(1200),
        "waited a fresh timeout after show: {:?}",
        left.elapsed()
    );
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn quiet_shutdown_answers_null_decision() {
    let (d, _acker) = quiet_daemon("quiet-stop", config(30)).await;
    let mut sse = SseClient::open(d.addr).await;
    let _ = sse.next_event(Duration::from_secs(5)).await;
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
    let id = wait_pending(&d).await;
    let (status, body) = d
        .call("POST", &format!("/v1/requests/{id}/seen"), None)
        .await;
    assert_eq!(status, 200, "{body}");
    // `fake` outlives the daemon, so the shutdown path can be checked after Drop.
    let fake = d.fake.clone();
    assert!(fake.shown().is_empty(), "banner before shutdown");
    drop(d);
    let (status, raw) = tokio::time::timeout(Duration::from_secs(5), req)
        .await
        .expect("shutdown did not answer")
        .unwrap();
    assert_eq!(status, 200);
    assert!(serde_json::from_str::<Value>(&raw).unwrap()["decision"].is_null());
    assert!(
        fake.shown().is_empty(),
        "shutdown while quiet showed a banner: {:?}",
        fake.shown()
    );
    drop(sse);
}

/// A widget that got `200` from `seen` may never see the banner afterwards:
/// the shutdown path must not start the show. Repeated because the old handler
/// spawned the show before its `select!`, losing the draw at random.
#[tokio::test(flavor = "multi_thread")]
async fn seen_200_is_seen_before_the_shutdown() {
    for round in 0..10 {
        let (d, _acker) = quiet_daemon(&format!("seen-stop-{round}"), config(30)).await;
        let mut sse = SseClient::open(d.addr).await;
        let _ = sse.next_event(Duration::from_secs(5)).await;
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
        let id = wait_pending(&d).await;
        let (status, body) = d
            .call("POST", &format!("/v1/requests/{id}/seen"), None)
            .await;
        assert_eq!(status, 200, "round {round}: {body}");
        // Right after the 200 the request still is pending (seen is not a
        // resolution) and nothing reached the screen.
        let (_, raw) = d.call("GET", "/v1/sessions", None).await;
        let listed: Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(
            listed["sessions"][0]["pending"][0]["id"].as_str(),
            Some(id.as_str()),
            "round {round}: the 200 resolved the request"
        );
        assert!(
            d.fake.shown().is_empty(),
            "round {round}: banner between the 200 and the shutdown: {:?}",
            d.fake.shown()
        );
        // The fake outlives the daemon, so what the shutdown path does is checked
        // after Drop.
        let fake = d.fake.clone();
        drop(d);
        let (status, raw) = tokio::time::timeout(Duration::from_secs(5), req)
            .await
            .expect("shutdown did not answer")
            .unwrap();
        assert_eq!(status, 200, "round {round}");
        assert!(serde_json::from_str::<Value>(&raw).unwrap()["decision"].is_null());
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert!(
            fake.shown().is_empty(),
            "round {round}: shutdown showed the banner it had already confirmed as seen: {:?}",
            fake.shown()
        );
        drop(sse);
    }
}

/// The last client leaving *because of* a stop must not show the banner: with a
/// delayed notifier the show would paint after the daemon had already confirmed
/// the request as seen. Both branches are ready in the same poll, so the handler
/// has to prefer `stopping`.
#[tokio::test(flavor = "multi_thread")]
async fn a_client_leaving_for_the_shutdown_shows_nothing() {
    for round in 0..5 {
        let (d, _acker) = quiet_daemon(&format!("left-stop-{round}"), config(30)).await;
        d.fake.set_delay(Duration::from_millis(100));
        let mut sse = SseClient::open(d.addr).await;
        let _ = sse.next_event(Duration::from_secs(5)).await;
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
        let id = wait_pending(&d).await;
        let (status, body) = d
            .call("POST", &format!("/v1/requests/{id}/seen"), None)
            .await;
        assert_eq!(status, 200, "round {round}: {body}");
        let fake = d.fake.clone();
        drop(d);
        let (status, raw) = tokio::time::timeout(Duration::from_secs(5), req)
            .await
            .expect("shutdown did not answer")
            .unwrap();
        assert_eq!(status, 200, "round {round}");
        assert!(serde_json::from_str::<Value>(&raw).unwrap()["decision"].is_null());
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert!(
            fake.shown().is_empty(),
            "round {round}: the leaving client's stop showed a banner: {:?}",
            fake.shown()
        );
        drop(sse);
    }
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
            started.elapsed() < Duration::from_secs(5),
            "pending did not appear"
        );
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

async fn try_call(
    addr: std::net::SocketAddr,
    method: &str,
    path: &str,
    auth: &str,
) -> Option<(u16, String)> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let mut stream = tokio::net::TcpStream::connect(addr).await.ok()?;
    stream
        .write_all(request_text(method, path, Some(auth), None).as_bytes())
        .await
        .ok()?;
    let mut buf = Vec::new();
    stream.read_to_end(&mut buf).await.ok()?;
    let raw = String::from_utf8(buf).ok()?;
    Some(parse_response(&raw))
}

/// Confirms every pending request as soon as it appears, like a widget that
/// draws it right away. The tests below care about when the notification falls
/// back when clients leave, not about the daemon's 3 s ack window: under a
/// loaded host their own HTTP round trips can be delayed past that window, and
/// the fallback banner would then be correct behavior rather than a failure.
struct Acker {
    task: tokio::task::JoinHandle<()>,
}

impl Acker {
    fn start(addr: std::net::SocketAddr) -> Acker {
        let task = tokio::spawn(async move {
            let auth = format!("Bearer {TOKEN}");
            let mut confirmed = std::collections::HashSet::new();
            loop {
                let Some((status, raw)) = try_call(addr, "GET", "/v1/sessions", &auth).await else {
                    break;
                };
                if status != 200 {
                    break;
                }
                let Ok(listed) = serde_json::from_str::<Value>(&raw) else {
                    break;
                };
                for session in listed["sessions"].as_array().into_iter().flatten() {
                    for pending in session["pending"].as_array().into_iter().flatten() {
                        let Some(id) = pending["id"].as_str() else {
                            continue;
                        };
                        if confirmed.contains(id) {
                            continue;
                        }
                        let path = format!("/v1/requests/{id}/seen");
                        if let Some((200, _)) = try_call(addr, "POST", &path, &auth).await {
                            confirmed.insert(id.to_string());
                        }
                    }
                }
                tokio::time::sleep(Duration::from_millis(2)).await;
            }
        });
        Acker { task }
    }
}

impl Drop for Acker {
    fn drop(&mut self) {
        self.task.abort();
    }
}

async fn quiet_daemon(tag: &str, cfg: sentinel::config::Config) -> (Daemon, Acker) {
    let d = Daemon::start(tag, cfg).await;
    let acker = Acker::start(d.addr);
    (d, acker)
}
