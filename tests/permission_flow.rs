//! `POST /v1/permission` end to end with a `FakeNotifier` (P1 Aprovar, P1 Daemon, P2 Sempre permitir, P2 Log).

mod common;

use common::*;
use sentinel::daemon::state::Resolution;
use sentinel::protocol::SessionOrigin;
use serde_json::{json, Value};
use std::net::SocketAddr;
use std::time::{Duration, Instant};
use tokio::io::AsyncWriteExt;
use tokio::net::TcpStream;
use tokio::task::JoinHandle;

const DENY_REASON: &str = "Negado pelo usuário na notificação";

/// Sends a permission request in the background; yields status and JSON body.
fn ask(addr: SocketAddr, body: String) -> JoinHandle<(u16, Value)> {
    tokio::spawn(async move {
        let auth = format!("Bearer {TOKEN}");
        let (status, raw) = http(addr, "POST", "/v1/permission", Some(&auth), Some(&body)).await;
        (status, serde_json::from_str(&raw).unwrap_or(Value::Null))
    })
}

fn null_decision() -> Value {
    json!({ "decision": null })
}

/// Polls `cond` every 5 ms; panics with `what` after `within`.
async fn wait_until(within: Duration, what: &str, mut cond: impl FnMut() -> bool) {
    let t = Instant::now();
    while !cond() {
        assert!(t.elapsed() < within, "not within {within:?}: {what}");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

/// Opens a raw connection, sends a permission request and leaves it waiting.
async fn ask_raw(addr: SocketAddr, body: &str) -> TcpStream {
    let mut s = TcpStream::connect(addr).await.unwrap();
    let auth = format!("Bearer {TOKEN}");
    s.write_all(request_text("POST", "/v1/permission", Some(&auth), Some(body)).as_bytes())
        .await
        .unwrap();
    s
}

async fn pending_count(d: &Daemon) -> usize {
    d.state
        .lock()
        .await
        .snapshot()
        .sessions
        .iter()
        .map(|s| s.pending.len())
        .sum()
}

#[tokio::test(flavor = "multi_thread")]
async fn notify_failure_returns_null_immediately() {
    let d = Daemon::start("notifyfail", config(30)).await;
    d.fake.set_fail(true);
    let t = Instant::now();
    let (status, v) = ask(d.addr, permission_json("s1", "/p/a", "ls", true))
        .await
        .unwrap();
    assert_eq!(status, 200);
    assert_eq!(v, null_decision());
    assert!(
        t.elapsed() < Duration::from_millis(500),
        "took {:?}",
        t.elapsed()
    );
    assert_eq!(pending_count(&d).await, 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn closing_notification_returns_null() {
    let d = Daemon::start("closed", config(30)).await;
    let req = ask(d.addr, permission_json("s1", "/p/a", "ls", true));
    let id = d.wait_shown(1, Duration::from_secs(2)).await[0].0;
    let t = Instant::now();
    d.fake.close_by_user(id);
    let (status, v) = req.await.unwrap();
    assert_eq!(status, 200);
    assert_eq!(v, null_decision());
    assert!(
        t.elapsed() < Duration::from_millis(500),
        "took {:?}",
        t.elapsed()
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn no_allow_without_click_on_any_failure_path() {
    let d = Daemon::start("noallow", config(1)).await;

    // Timeout.
    let (_, v) = ask(d.addr, permission_json("t", "/p/t", "ls", true))
        .await
        .unwrap();
    assert_eq!(v, null_decision(), "timeout");

    // Closed by the user.
    let req = ask(d.addr, permission_json("c", "/p/c", "ls", true));
    let id = d.wait_shown(2, Duration::from_secs(2)).await[1].0;
    d.fake.close_by_user(id);
    assert_eq!(req.await.unwrap().1, null_decision(), "closed");

    // A key that is not a permission button.
    let req = ask(d.addr, permission_json("k", "/p/k", "ls", true));
    let id = d.wait_shown(3, Duration::from_secs(2)).await[2].0;
    d.fake.click(id, "open");
    d.fake.click(id, "dismiss");
    assert_eq!(req.await.unwrap().1, null_decision(), "unknown key");

    // A click on another request allows only that one.
    let a = ask(d.addr, permission_json("a", "/p/a", "ls", true));
    let b = ask(d.addr, permission_json("b", "/p/b", "ls", true));
    let shown = d.wait_shown(5, Duration::from_secs(2)).await;
    let id_a = shown[3..].iter().find(|(_, s)| s.title == "a").unwrap().0;
    d.fake.click(id_a, "approve");
    d.fake.click(id_a, "always");
    assert_eq!(a.await.unwrap().1["decision"], "allow");
    assert_eq!(
        b.await.unwrap().1,
        null_decision(),
        "click on other request"
    );

    // Notify error.
    d.fake.set_fail(true);
    let (_, v) = ask(d.addr, permission_json("e", "/p/e", "ls", true))
        .await
        .unwrap();
    assert_eq!(v, null_decision(), "notify error");
    d.fake.set_fail(false);

    // Disconnect: no response to read; the logged decision is null.
    let conn = ask_raw(d.addr, &permission_json("x", "/p/x", "ls", true)).await;
    d.wait_shown(6, Duration::from_secs(2)).await;
    drop(conn);
    wait_until(Duration::from_secs(2), "disconnect logged", || {
        d.log_lines().iter().any(|l| l["session_id"] == "x")
    })
    .await;
    let line = d
        .log_lines()
        .into_iter()
        .find(|l| l["session_id"] == "x")
        .unwrap();
    assert!(line["decision"].is_null(), "disconnect: {line}");

    // Only the clicked request was ever allowed.
    let allowed: Vec<Value> = d
        .log_lines()
        .into_iter()
        .filter(|l| l["decision"] == "allow")
        .collect();
    assert_eq!(allowed.len(), 1);
    assert_eq!(allowed[0]["session_id"], "a");

    // Shutdown.
    let req = ask(d.addr, permission_json("z", "/p/z", "ls", true));
    d.wait_shown(7, Duration::from_secs(2)).await;
    d.stop().await;
    assert_eq!(req.await.unwrap().1, null_decision(), "shutdown");
}

#[tokio::test(flavor = "multi_thread")]
async fn notification_shown_within_500ms() {
    let d = Daemon::start("latency", config(30)).await;
    let t = Instant::now();
    let req = ask(d.addr, permission_json("s1", "/p/a", "ls", true));
    let shown = d.wait_shown(1, Duration::from_millis(500)).await;
    assert!(t.elapsed() <= Duration::from_millis(500));
    d.fake.click(shown[0].0, "deny");
    assert_eq!(req.await.unwrap().1["decision"], "deny");
}

#[tokio::test(flavor = "multi_thread")]
async fn pending_body_reaches_the_widget_unescaped() {
    let d = Daemon::start("pending-plain", config(30)).await;
    let ask = ask(
        d.addr,
        permission_json(
            "s-plain",
            "/p/plain",
            "ls > out.txt 2>&1 && cat out.txt",
            false,
        ),
    );
    let shown = d.wait_shown(1, Duration::from_secs(2)).await;
    // The notification is markup, so it is escaped there...
    assert!(
        shown[0].1.body.contains("&amp;&amp;"),
        "{}",
        shown[0].1.body
    );
    // ...but the stream and the widget, which draw no markup, get the raw text.
    let (public_id, body) = {
        let st = d.state.lock().await;
        let p = st
            .snapshot()
            .sessions
            .iter()
            .flat_map(|s| s.pending.clone())
            .next()
            .unwrap();
        (p.id, p.body)
    };
    assert!(!body.contains("&amp;"), "{body}");
    assert!(!body.contains("&gt;"), "{body}");
    // Decide so the blocked request ends now instead of waiting for its timeout.
    {
        let mut st = d.state.lock().await;
        let id = st.find_public(&public_id).unwrap();
        st.resolve(id, Resolution::Deny);
    }
    let _ = ask.await;
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn concurrent_requests_get_separate_notifications_and_own_decisions() {
    let d = Daemon::start("concurrent", config(30)).await;
    let alpha = ask(
        d.addr,
        permission_json("s-alpha", "/p/alpha", "npm test", true),
    );
    let beta = ask(
        d.addr,
        permission_json("s-beta", "/p/beta", "rm -rf build", true),
    );
    let shown = d.wait_shown(2, Duration::from_secs(2)).await;
    assert_eq!(shown.len(), 2);
    let id_of = |title: &str| shown.iter().find(|(_, s)| s.title == title).unwrap().0;
    let (id_alpha, id_beta) = (id_of("alpha"), id_of("beta"));
    assert_ne!(id_alpha, id_beta);
    assert!(shown
        .iter()
        .any(|(i, s)| *i == id_alpha && s.body.contains("npm test")));
    assert!(shown
        .iter()
        .any(|(i, s)| *i == id_beta && s.body.contains("rm -rf build")));

    d.fake.click(id_beta, "deny");
    d.fake.click(id_alpha, "approve");
    let (_, a) = alpha.await.unwrap();
    let (_, b) = beta.await.unwrap();
    assert_eq!(a, json!({ "decision": "allow" }));
    assert_eq!(b, json!({ "decision": "deny", "reason": DENY_REASON }));
}

#[tokio::test(flavor = "multi_thread")]
async fn notification_closed_on_every_resolution_path() {
    let d = Daemon::start("closeall", config(1)).await;

    // Click.
    let req = ask(d.addr, permission_json("click", "/p/click", "ls", true));
    let id = d.wait_shown(1, Duration::from_secs(2)).await[0].0;
    d.fake.click(id, "approve");
    req.await.unwrap();
    wait_until(Duration::from_secs(1), "closed after click", || {
        d.fake.closed().contains(&id)
    })
    .await;

    // Timeout.
    let req = ask(d.addr, permission_json("timeout", "/p/timeout", "ls", true));
    let id = d.wait_shown(2, Duration::from_secs(2)).await[1].0;
    assert!(!d.fake.closed().contains(&id));
    req.await.unwrap();
    wait_until(Duration::from_secs(1), "closed after timeout", || {
        d.fake.closed().contains(&id)
    })
    .await;

    // Disconnect.
    let conn = ask_raw(d.addr, &permission_json("gone", "/p/gone", "ls", true)).await;
    let id = d.wait_shown(3, Duration::from_secs(2)).await[2].0;
    drop(conn);
    wait_until(Duration::from_secs(1), "closed after disconnect", || {
        d.fake.closed().contains(&id)
    })
    .await;

    // Error: the notification failed, so nothing of the request stays on screen.
    d.fake.set_fail(true);
    ask(d.addr, permission_json("err", "/p/err", "ls", true))
        .await
        .unwrap();
    d.fake.set_fail(false);
    assert_eq!(d.fake.shown().len(), 3);

    // Shutdown.
    let req = ask(d.addr, permission_json("stop", "/p/stop", "ls", true));
    let id = d.wait_shown(4, Duration::from_secs(2)).await[3].0;
    let fake = d.fake.clone();
    d.stop().await;
    req.await.unwrap();
    wait_until(Duration::from_secs(1), "closed after shutdown", || {
        fake.closed().contains(&id)
    })
    .await;

    assert!(fake.open().is_empty(), "still open: {:?}", fake.open());
}

#[tokio::test(flavor = "multi_thread")]
async fn slow_notify_still_times_out_from_request_arrival() {
    let d = Daemon::start("slownotify", config(1)).await;
    let delay = Duration::from_secs(3);
    d.fake.set_delay(delay);
    let t = Instant::now();
    let (status, v) = ask(d.addr, permission_json("s1", "/p/a", "ls", true))
        .await
        .unwrap();
    let took = t.elapsed();
    assert_eq!(status, 200);
    assert_eq!(v, null_decision());
    assert!(took <= Duration::from_secs(2), "answered after {took:?}");
    assert_eq!(pending_count(&d).await, 0);

    // The notification that lands after the answer is closed, not left on screen.
    let id = d.wait_shown(1, delay + Duration::from_secs(1)).await[0].0;
    wait_until(Duration::from_secs(1), "late notification closed", || {
        d.fake.closed().contains(&id)
    })
    .await;
    assert!(d.fake.open().is_empty(), "still open: {:?}", d.fake.open());
}

#[tokio::test(flavor = "multi_thread")]
async fn shutdown_does_not_wait_for_slow_notify() {
    let d = Daemon::start("slowstop", config(30)).await;
    let delay = Duration::from_secs(3);
    d.fake.set_delay(delay);
    let req = ask(d.addr, permission_json("s1", "/p/a", "ls", true));
    wait_until(Duration::from_secs(2), "request pending", || {
        d.state
            .try_lock()
            .map(|st| st.snapshot().sessions.iter().any(|s| !s.pending.is_empty()))
            .unwrap_or(false)
    })
    .await;
    assert!(d.fake.shown().is_empty(), "Notify should still be pending");

    let fake = d.fake.clone();
    let t = Instant::now();
    d.stop().await;
    let took = t.elapsed();
    assert!(took <= Duration::from_secs(1), "stop took {took:?}");
    let (status, v) = req.await.unwrap();
    assert_eq!(status, 200);
    assert_eq!(v, null_decision());

    // The notification that lands after shutdown is closed, not left on screen.
    wait_until(
        delay + Duration::from_secs(1),
        "late notification closed",
        || fake.shown().len() == 1 && fake.closed().contains(&fake.shown()[0].0),
    )
    .await;
    assert!(fake.open().is_empty(), "still open: {:?}", fake.open());
}

#[tokio::test(flavor = "multi_thread")]
async fn hook_disconnect_removes_pending_and_closes_notification() {
    let d = Daemon::start("disconnect", config(30)).await;
    let conn = ask_raw(d.addr, &permission_json("s1", "/p/a", "ls", true)).await;
    let id = d.wait_shown(1, Duration::from_secs(2)).await[0].0;
    assert_eq!(pending_count(&d).await, 1);

    let t = Instant::now();
    drop(conn);
    loop {
        let gone = pending_count(&d).await == 0 && d.fake.closed().contains(&id);
        if gone {
            break;
        }
        assert!(
            t.elapsed() <= Duration::from_secs(1),
            "pending {} / closed {:?} after 1 s",
            pending_count(&d).await,
            d.fake.closed()
        );
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    assert!(d.fake.open().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn always_click_returns_allow_with_remember_rule() {
    let d = Daemon::start("always", config(30)).await;
    let req = ask(
        d.addr,
        permission_json("s1", "/p/a", "npm run test:unit", true),
    );
    let id = d.wait_shown(1, Duration::from_secs(2)).await[0].0;
    d.fake.click(id, "always");
    let (status, v) = req.await.unwrap();
    assert_eq!(status, 200);
    assert_eq!(
        v,
        json!({ "decision": "allow", "remember": "Bash(npm run test:*)" })
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn log_line_has_required_fields_per_resolution() {
    let d = Daemon::start("log", config(1)).await;

    let clicks = [
        ("approve", "approve"),
        ("deny", "deny"),
        ("always", "always"),
    ];
    for (n, (session, key)) in clicks.iter().enumerate() {
        let req = ask(d.addr, permission_json(session, "/p/x", "ls", true));
        let id = d.wait_shown(n + 1, Duration::from_secs(2)).await[n].0;
        d.fake.click(id, key);
        req.await.unwrap();
    }
    ask(d.addr, permission_json("timeout", "/p/x", "ls", true))
        .await
        .unwrap();
    let req = ask(d.addr, permission_json("closed", "/p/x", "ls", true));
    let id = d.wait_shown(5, Duration::from_secs(2)).await[4].0;
    d.fake.close_by_user(id);
    req.await.unwrap();
    d.fake.set_fail(true);
    ask(d.addr, permission_json("error", "/p/x", "ls", true))
        .await
        .unwrap();
    d.fake.set_fail(false);
    let conn = ask_raw(d.addr, &permission_json("disconnect", "/p/x", "ls", true)).await;
    d.wait_shown(6, Duration::from_secs(2)).await;
    drop(conn);
    // Events log a line too, with nulls where a decision does not apply.
    d.call(
        "POST",
        "/v1/event",
        Some(&stop_event_json("ev-stop", "/p/x", "Terminei.")),
    )
    .await;
    let notification = json!({
        "session_id": "ev-notification", "cwd": "/p/x", "hook_event": "Notification",
        "notification_type": "idle_prompt", "message": "Claude está esperando",
    })
    .to_string();
    d.call("POST", "/v1/event", Some(&notification)).await;
    wait_until(Duration::from_secs(2), "9 log lines", || {
        d.log_lines().len() == 9
    })
    .await;

    let expected = [
        ("approve", json!("allow"), "notification"),
        ("deny", json!("deny"), "notification"),
        ("always", json!("allow"), "notification"),
        ("timeout", Value::Null, "timeout"),
        ("closed", Value::Null, "closed"),
        ("error", Value::Null, "error"),
        ("disconnect", Value::Null, "disconnect"),
    ];
    let lines = d.log_lines();
    for (session, decision, source) in expected {
        let l = lines
            .iter()
            .find(|l| l["session_id"] == session)
            .unwrap_or_else(|| panic!("no line for {session}"));
        for key in [
            "ts",
            "session_id",
            "event",
            "tool",
            "decision",
            "source",
            "latency_ms",
        ] {
            assert!(l.get(key).is_some(), "{session}: missing {key} in {l}");
        }
        assert!(!l["ts"].as_str().unwrap().is_empty());
        assert_eq!(l["event"], "PermissionRequest", "{session}");
        assert_eq!(l["tool"], "Bash", "{session}");
        assert_eq!(l["decision"], decision, "{session}");
        assert_eq!(l["source"], source, "{session}");
        assert!(l["latency_ms"].is_u64(), "{session}: {l}");
    }
    let timeout = lines.iter().find(|l| l["session_id"] == "timeout").unwrap();
    assert!(timeout["latency_ms"].as_u64().unwrap() >= 1000);

    for (session, event) in [("ev-stop", "Stop"), ("ev-notification", "Notification")] {
        let l = lines
            .iter()
            .find(|l| l["session_id"] == session)
            .unwrap_or_else(|| panic!("no line for {session}"));
        for key in [
            "ts",
            "session_id",
            "event",
            "tool",
            "decision",
            "source",
            "latency_ms",
        ] {
            assert!(l.get(key).is_some(), "{session}: missing {key} in {l}");
        }
        assert!(!l["ts"].as_str().unwrap().is_empty(), "{session}");
        assert_eq!(l["event"], event, "{session}");
        for key in ["tool", "decision", "source", "latency_ms"] {
            assert_eq!(l[key], Value::Null, "{session}: {key} in {l}");
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn log_write_failure_does_not_affect_decisions() {
    let paths = temp_paths("logfail");
    // The state dir's parent is a regular file, so the log cannot be written.
    let blocker = paths.state_dir.parent().unwrap().to_path_buf();
    std::fs::create_dir_all(blocker.parent().unwrap()).unwrap();
    std::fs::write(&blocker, "not a dir").unwrap();
    let d = Daemon::start_with(paths, config(1)).await;

    let req = ask(d.addr, permission_json("s1", "/p/a", "ls", true));
    let id = d.wait_shown(1, Duration::from_secs(2)).await[0].0;
    d.fake.click(id, "approve");
    assert_eq!(req.await.unwrap(), (200, json!({ "decision": "allow" })));

    let req = ask(d.addr, permission_json("s2", "/p/b", "ls", true));
    let id = d.wait_shown(2, Duration::from_secs(2)).await[1].0;
    d.fake.click(id, "deny");
    assert_eq!(
        req.await.unwrap(),
        (200, json!({ "decision": "deny", "reason": DENY_REASON }))
    );

    let req = ask(
        d.addr,
        permission_json("s3", "/p/c", "npm run test:x", true),
    );
    let id = d.wait_shown(3, Duration::from_secs(2)).await[2].0;
    d.fake.click(id, "always");
    assert_eq!(
        req.await.unwrap(),
        (
            200,
            json!({ "decision": "allow", "remember": "Bash(npm run test:*)" })
        )
    );

    assert_eq!(
        ask(d.addr, permission_json("s4", "/p/d", "ls", true))
            .await
            .unwrap(),
        (200, null_decision())
    );
    assert!(!d.paths.events_file().exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn owner_change_answers_shown_requests_null_and_logs_closed() {
    let d = Daemon::start("ownerclosed", config(30)).await;
    let req = ask(d.addr, permission_json("s1", "/p/a", "ls", true));
    let id = d.wait_shown(1, Duration::from_secs(2)).await[0].0;
    let t = Instant::now();
    while d.state.lock().await.request_by_notif(id).is_none() {
        assert!(
            t.elapsed() < Duration::from_secs(1),
            "notification not linked"
        );
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    let t = Instant::now();
    d.fake.change_owner();
    let (status, v) = req.await.unwrap();
    assert_eq!(status, 200);
    assert_eq!(v, null_decision());
    assert!(
        t.elapsed() < Duration::from_secs(1),
        "took {:?}",
        t.elapsed()
    );
    let lines = d.log_lines();
    let last = lines.last().expect("log line");
    assert_eq!(last["source"], "closed");
    assert_eq!(last["session_id"], "s1");
}

#[tokio::test(flavor = "multi_thread")]
async fn owner_change_skips_request_waiting_for_notify() {
    let d = Daemon::start("ownerwait", config(30)).await;
    d.fake.set_delay(Duration::from_millis(500));
    let req = ask(d.addr, permission_json("s1", "/p/a", "ls", true));
    let t = Instant::now();
    while pending_count(&d).await == 0 {
        assert!(t.elapsed() < Duration::from_secs(1), "request not pending");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    assert!(d.fake.shown().is_empty());
    d.fake.change_owner();
    let id = d.wait_shown(1, Duration::from_secs(2)).await[0].0;
    d.fake.click(id, "approve");
    let (status, v) = req.await.unwrap();
    assert_eq!(status, 200);
    assert_eq!(v["decision"], "allow");
}

#[tokio::test(flavor = "multi_thread")]
async fn owner_change_close_does_not_dismiss_new_request() {
    let d = Daemon::start("ownercollide", config(30)).await;
    let first = ask(d.addr, permission_json("s1", "/p/a", "ls", true));
    let old_id = d.wait_shown(1, Duration::from_secs(2)).await[0].0;
    let t = Instant::now();
    while d.state.lock().await.request_by_notif(old_id).is_none() {
        assert!(
            t.elapsed() < Duration::from_secs(1),
            "notification not linked"
        );
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    d.fake.change_owner();
    let second = ask(d.addr, permission_json("s2", "/p/b", "pwd", true));
    let shown = d.wait_shown(2, Duration::from_secs(2)).await;
    let new_id = shown[1].0;
    assert_eq!(
        new_id, old_id,
        "a new notification server numbers from 1 again"
    );
    wait_until(
        Duration::from_secs(1),
        "first request answered after owner change",
        || first.is_finished(),
    )
    .await;
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(
        d.fake.open().contains(&new_id),
        "CloseNotification of the old id must not dismiss the new server's notification"
    );
    d.fake.click(new_id, "approve");
    assert_eq!(second.await.unwrap().1["decision"], "allow");
    assert_eq!(first.await.unwrap().1, null_decision());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_permission_request_stores_the_origin() {
    let d = Daemon::start("permission-origin", config(30)).await;
    let mut body: Value = serde_json::from_str(&permission_json("s1", "/p/a", "ls", true)).unwrap();
    body["claude_pid"] = json!(123);
    body["origin"] = json!({"kind": "orca", "id": "repo::/p", "target": "1:2"});
    let req = ask(d.addr, body.to_string());
    let shown = d.wait_shown(1, Duration::from_secs(2)).await;
    assert_eq!(
        d.state.lock().await.origin_of("s1").cloned(),
        Some(SessionOrigin {
            kind: "orca".into(),
            id: Some("repo::/p".into()),
            target: Some("1:2".into()),
        })
    );
    d.fake.click(shown[0].0, "deny");
    assert_eq!(req.await.unwrap().1["decision"], "deny");

    // No origin and the agent found: the stored origin is cleared.
    let mut body: Value = serde_json::from_str(&permission_json("s1", "/p/a", "ls", true)).unwrap();
    body["claude_pid"] = json!(123);
    let req = ask(d.addr, body.to_string());
    let shown = d.wait_shown(2, Duration::from_secs(2)).await;
    assert_eq!(d.state.lock().await.origin_of("s1").cloned(), None);
    d.fake.click(shown[1].0, "deny");
    assert_eq!(req.await.unwrap().1["decision"], "deny");
}

#[tokio::test(flavor = "multi_thread")]
async fn notification_action_not_offered_is_ignored_and_request_stays_open() {
    let d = Daemon::start("notif-no-approve", config(30)).await;
    // opencode edit without its patch: the notification only offers Negar.
    let body = json!({
        "session_id": "no-approve",
        "cwd": "/p/a",
        "hook_event": "PermissionRequest",
        "tool": "edit",
        "agent": "opencode",
        "input": { "resources": ["work/file.txt"] },
    })
    .to_string();
    let req = ask(d.addr, body);
    let shown = d.wait_shown(1, Duration::from_secs(2)).await;
    let labels: Vec<&str> = shown[0]
        .1
        .actions
        .iter()
        .map(|(_, label)| label.as_str())
        .collect();
    assert_eq!(labels, ["Negar"]);

    d.fake.click(shown[0].0, "approve");
    tokio::time::sleep(Duration::from_millis(150)).await;
    assert!(
        !req.is_finished(),
        "approve was not offered and must be ignored"
    );
    assert_eq!(pending_count(&d).await, 1);

    d.fake.click(shown[0].0, "deny");
    assert_eq!(req.await.unwrap().1["decision"], "deny");
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn cut_command_notification_accepts_only_its_remaining_actions() {
    let d = Daemon::start("notif-cut", config(30)).await;
    let cmd = "a".repeat(201);
    let req = ask(d.addr, permission_json("cut", "/p/a", &cmd, true));
    let shown = d.wait_shown(1, Duration::from_secs(2)).await;
    let labels: Vec<&str> = shown[0]
        .1
        .actions
        .iter()
        .map(|(_, label)| label.as_str())
        .collect();
    assert_eq!(labels, ["Negar"]);

    for key in ["approve", "always"] {
        d.fake.click(shown[0].0, key);
        tokio::time::sleep(Duration::from_millis(150)).await;
        assert!(
            !req.is_finished(),
            "{key} was not offered and must be ignored"
        );
        assert_eq!(pending_count(&d).await, 1, "{key}");
    }

    d.fake.click(shown[0].0, "deny");
    assert_eq!(
        req.await.unwrap().1,
        json!({ "decision": "deny", "reason": DENY_REASON })
    );
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn long_command_denies_by_notification_and_post_and_refuses_approval() {
    let d = Daemon::start("long-deny", config(30)).await;
    let cmd = "a".repeat(4001);

    // Notification path: only Negar is offered; the unoffered actions are ignored.
    let req = ask(d.addr, permission_json("long-click", "/p/a", &cmd, true));
    let shown = d.wait_shown(1, Duration::from_secs(2)).await;
    let labels: Vec<&str> = shown[0]
        .1
        .actions
        .iter()
        .map(|(_, label)| label.as_str())
        .collect();
    assert_eq!(labels, ["Negar"]);
    assert!(shown[0]
        .1
        .body
        .contains("Para aprovar, responda no terminal."));
    d.fake.click(shown[0].0, "approve");
    d.fake.click(shown[0].0, "always");
    tokio::time::sleep(Duration::from_millis(150)).await;
    assert!(!req.is_finished(), "unoffered action resolved the request");
    assert_eq!(pending_count(&d).await, 1);
    d.fake.click(shown[0].0, "deny");
    let (status, v) = req.await.unwrap();
    assert_eq!(status, 200);
    assert_eq!(v, json!({ "decision": "deny", "reason": DENY_REASON }));

    // POST path: Approve and Always are 409, Deny is accepted.
    let req = ask(d.addr, permission_json("long-post", "/p/a", &cmd, true));
    d.wait_shown(2, Duration::from_secs(2)).await;
    let (_, raw) = d.call("GET", "/v1/sessions", None).await;
    let sessions: Value = serde_json::from_str(&raw).unwrap();
    let session = sessions["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == "long-post")
        .unwrap();
    let p = &session["pending"][0];
    assert_eq!(p["can_decide"], true);
    assert_eq!(p["can_approve"], false);
    assert_eq!(p["can_always"], false);
    let id = p["id"].as_str().unwrap();
    let route = format!("/v1/requests/{id}/decision");
    for action in ["approve", "always"] {
        let body = json!({ "action": action }).to_string();
        assert_eq!(d.call("POST", &route, Some(&body)).await.0, 409);
    }
    assert_eq!(pending_count(&d).await, 1);
    let deny = json!({ "action": "deny" }).to_string();
    assert_eq!(d.call("POST", &route, Some(&deny)).await.0, 200);
    let (status, v) = req.await.unwrap();
    assert_eq!(status, 200);
    assert_eq!(v, json!({ "decision": "deny", "reason": DENY_REASON }));
    d.stop().await;
}
