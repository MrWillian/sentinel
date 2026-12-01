//! Adversarial checks for the widget audit (WSEC-08 and later).

mod common;

use common::*;
use serde_json::{json, Value};
use std::time::{Duration, Instant};

#[tokio::test(flavor = "multi_thread")]
async fn seen_unknown_or_resolved_is_409() {
    let d = Daemon::start("seen-route", config(30)).await;
    let pending = {
        let addr = d.addr;
        let body = permission_json("s1", "/p/a", "ls", false);
        tokio::spawn(async move {
            let auth = format!("Bearer {TOKEN}");
            http(addr, "POST", "/v1/permission", Some(&auth), Some(&body)).await
        })
    };
    d.wait_shown(1, Duration::from_secs(2)).await;
    let (_, raw) = d.call("GET", "/v1/sessions", None).await;
    let sessions: Value = serde_json::from_str(&raw).unwrap();
    let id = sessions["sessions"][0]["pending"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();

    let (status, _) = http(
        d.addr,
        "POST",
        &format!("/v1/requests/{id}/seen"),
        None,
        None,
    )
    .await;
    assert_eq!(status, 401);

    let (status, body) = d
        .call("POST", &format!("/v1/requests/{id}/seen"), None)
        .await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body, r#"{"ok":true}"#);

    let (_, still) = d.call("GET", "/v1/sessions", None).await;
    let still: Value = serde_json::from_str(&still).unwrap();
    assert_eq!(still["sessions"][0]["pending"][0]["id"], id);

    let (status, _) = d
        .call(
            "POST",
            &format!("/v1/requests/{id}/decision"),
            Some(r#"{"action":"deny"}"#),
        )
        .await;
    assert_eq!(status, 200);
    let (status, _) = pending.await.unwrap();
    assert_eq!(status, 200);

    let (status, _) = d
        .call("POST", &format!("/v1/requests/{id}/seen"), None)
        .await;
    assert_eq!(status, 409);

    let (status, _) = d.call("POST", "/v1/requests/r-999/seen", None).await;
    assert_eq!(status, 409);

    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn unacknowledged_request_is_shown_after_3s() {
    let d = Daemon::start("ack-missing", config(30)).await;
    let mut sse = SseClient::open(d.addr).await;
    let _ = sse.next_event(Duration::from_secs(2)).await;
    let started = Instant::now();
    let addr = d.addr;
    let req = tokio::spawn(async move {
        let auth = format!("Bearer {TOKEN}");
        http(
            addr,
            "POST",
            "/v1/permission",
            Some(&auth),
            Some(&permission_json("s1", "/p/a", "ls", false)),
        )
        .await
    });
    let shown = d.wait_shown(1, Duration::from_secs(5)).await;
    let elapsed = started.elapsed();
    assert!(
        elapsed >= Duration::from_secs(3) && elapsed < Duration::from_secs(4),
        "show at {elapsed:?}, want 3s..4s"
    );
    d.fake.click(shown[0].0, "deny");
    let (status, _) = req.await.unwrap();
    assert_eq!(status, 200);
    drop(sse);
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn acknowledged_request_is_not_shown() {
    let d = Daemon::start("ack-in-time", config(5)).await;
    let mut sse = SseClient::open(d.addr).await;
    let _ = sse.next_event(Duration::from_secs(2)).await;
    let started = Instant::now();
    let addr = d.addr;
    let req = tokio::spawn(async move {
        let auth = format!("Bearer {TOKEN}");
        http(
            addr,
            "POST",
            "/v1/permission",
            Some(&auth),
            Some(&permission_json("s1", "/p/a", "ls", false)),
        )
        .await
    });
    let id = pending_id(&d).await;
    tokio::time::sleep_until(tokio::time::Instant::from_std(started) + Duration::from_secs(1))
        .await;
    let (status, body) = d
        .call("POST", &format!("/v1/requests/{id}/seen"), None)
        .await;
    assert_eq!(status, 200, "{body}");
    let (status, raw) = req.await.unwrap();
    assert_eq!(status, 200);
    assert!(serde_json::from_str::<Value>(&raw).unwrap()["decision"].is_null());
    assert!(
        d.fake.shown().is_empty(),
        "seen in 1s still showed: {:?}",
        d.fake.shown()
    );
    let elapsed = started.elapsed();
    assert!(
        elapsed >= Duration::from_secs(5) && elapsed < Duration::from_secs(7),
        "timeout left the arrival clock: {elapsed:?}"
    );
    drop(sse);
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn ack_fallback_keeps_arrival_deadline() {
    let d = Daemon::start("ack-deadline", config(6)).await;
    let mut sse = SseClient::open(d.addr).await;
    let _ = sse.next_event(Duration::from_secs(2)).await;
    let started = Instant::now();
    let addr = d.addr;
    let req = tokio::spawn(async move {
        let auth = format!("Bearer {TOKEN}");
        http(
            addr,
            "POST",
            "/v1/permission",
            Some(&auth),
            Some(&permission_json("s1", "/p/a", "ls", false)),
        )
        .await
    });
    let _ = d.wait_shown(1, Duration::from_secs(5)).await;
    let shown_at = Instant::now();
    assert!(
        shown_at.duration_since(started) >= Duration::from_secs(3)
            && shown_at.duration_since(started) < Duration::from_secs(4),
        "ack show at {:?}",
        shown_at.duration_since(started)
    );
    let (status, raw) = req.await.unwrap();
    assert_eq!(status, 200);
    assert!(serde_json::from_str::<Value>(&raw).unwrap()["decision"].is_null());
    let elapsed = started.elapsed();
    assert!(
        elapsed >= Duration::from_secs(6) && elapsed < Duration::from_secs(8),
        "deadline restarted from the ack show: {elapsed:?}"
    );
    assert!(
        shown_at.elapsed() < Duration::from_secs(4),
        "waited a fresh timeout after show: {:?}",
        shown_at.elapsed()
    );
    drop(sse);
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn no_client_shows_without_ack_wait() {
    let d = Daemon::start("ack-none", config(30)).await;
    let started = Instant::now();
    let addr = d.addr;
    let req = tokio::spawn(async move {
        let auth = format!("Bearer {TOKEN}");
        http(
            addr,
            "POST",
            "/v1/permission",
            Some(&auth),
            Some(&permission_json("s1", "/p/a", "ls", false)),
        )
        .await
    });
    let shown = d.wait_shown(1, Duration::from_secs(2)).await;
    assert!(
        started.elapsed() < Duration::from_secs(1),
        "no client waited for the ack window: {:?}",
        started.elapsed()
    );
    d.fake.click(shown[0].0, "deny");
    let (status, _) = req.await.unwrap();
    assert_eq!(status, 200);
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn session_name_is_escaped_in_sessions_and_stream() {
    let d = Daemon::start("name-escape", config(30)).await;
    let (status, _) = d
        .call(
            "POST",
            "/v1/event",
            Some(
                &json!({
                    "session_id": "s1",
                    "cwd": "/tmp/a\n\u{0007}\u{2028}\u{061c}\u{00a0}\u{034f}z",
                    "hook_event": "UserPromptSubmit",
                })
                .to_string(),
            ),
        )
        .await;
    assert_eq!(status, 202);
    let (_, raw) = d.call("GET", "/v1/sessions", None).await;
    let sessions: Value = serde_json::from_str(&raw).unwrap();
    let escaped = "a\\n\\u{07}\\u{2028}\\u{061c}\\u{00a0}\\u{034f}z";
    assert_eq!(sessions["sessions"][0]["name"], escaped);
    assert_eq!(
        sessions["sessions"][0]["cwd"],
        "/tmp/a\n\u{0007}\u{2028}\u{061c}\u{00a0}\u{034f}z"
    );

    let mut sse = SseClient::open(d.addr).await;
    let event = sse.next_event(Duration::from_secs(2)).await;
    assert_eq!(event.event, "snapshot");
    let snap: Value = serde_json::from_str(&event.data).unwrap();
    assert_eq!(snap["sessions"][0]["name"], escaped);
    drop(sse);
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn ascii_session_name_keeps_notification_title() {
    let d = Daemon::start("name-ascii", config(30)).await;
    let (status, _) = d
        .call(
            "POST",
            "/v1/event",
            Some(
                &json!({
                    "session_id": "s1",
                    "cwd": "/tmp/demo",
                    "hook_event": "Stop",
                    "last_assistant_message": "ok",
                })
                .to_string(),
            ),
        )
        .await;
    assert_eq!(status, 202);
    let status_title = d.wait_shown(1, Duration::from_secs(2)).await[0]
        .1
        .title
        .clone();
    assert_eq!(status_title, "demo");

    let addr = d.addr;
    let req = tokio::spawn(async move {
        let auth = format!("Bearer {TOKEN}");
        http(
            addr,
            "POST",
            "/v1/permission",
            Some(&auth),
            Some(&permission_json("s1", "/tmp/demo", "ls", false)),
        )
        .await
    });
    let shown = d.wait_shown(2, Duration::from_secs(2)).await;
    assert_eq!(shown[1].1.title, "demo");
    d.fake.click(shown[1].0, "deny");
    let (code, _) = req.await.unwrap();
    assert_eq!(code, 200);
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn stop_fills_snippet_per_rf11() {
    let d = Daemon::start("snippet-stop", config(30)).await;

    d.call(
        "POST",
        "/v1/event",
        Some(
            &json!({
                "session_id": "s1",
                "cwd": "/p/alpha",
                "hook_event": "Stop",
                "last_assistant_message": format!("{}fim", "a".repeat(200)),
            })
            .to_string(),
        ),
    )
    .await;
    d.wait_shown(1, Duration::from_secs(2)).await;
    assert_eq!(
        session_snippet(&d).await,
        json!(format!("{}fim", "a".repeat(197)))
    );

    std::fs::create_dir_all(&d.paths.home).unwrap();
    let path = d.paths.home.join("session.jsonl");
    let reply = format!("{}JSONL", "b".repeat(300));
    let line = json!({
        "type": "assistant",
        "message": { "role": "assistant", "content": [{ "type": "text", "text": reply }] }
    });
    std::fs::write(&path, format!("{line}\n")).unwrap();
    d.call(
        "POST",
        "/v1/event",
        Some(
            &json!({
                "session_id": "s1",
                "cwd": "/p/alpha",
                "hook_event": "Stop",
                "transcript_path": path,
            })
            .to_string(),
        ),
    )
    .await;
    d.wait_shown(2, Duration::from_secs(2)).await;
    assert_eq!(
        session_snippet(&d).await,
        json!(format!("{}JSONL", "b".repeat(195)))
    );

    d.call(
        "POST",
        "/v1/event",
        Some(
            &json!({
                "session_id": "s1",
                "cwd": "/p/alpha",
                "hook_event": "Stop",
            })
            .to_string(),
        ),
    )
    .await;
    d.wait_shown(3, Duration::from_secs(2)).await;
    assert_eq!(session_snippet(&d).await, json!("Turno encerrado."));
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn snippet_keeps_markup_the_status_escapes() {
    let d = Daemon::start("snippet-markup", config(30)).await;
    d.call(
        "POST",
        "/v1/event",
        Some(
            &json!({
                "session_id": "s1",
                "cwd": "/p/alpha",
                "hook_event": "Stop",
                "last_assistant_message": "a < b & c",
            })
            .to_string(),
        ),
    )
    .await;
    let shown = d.wait_shown(1, Duration::from_secs(2)).await;
    assert_eq!(shown[0].1.body, "a &lt; b &amp; c");
    assert_eq!(session_snippet(&d).await, json!("a < b & c"));
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn waiting_notification_stores_each_message() {
    let d = Daemon::start("snippet-waiting", config(30)).await;
    for kind in [
        "idle_prompt",
        "elicitation_dialog",
        "elicitation_url_dialog",
        "agent_needs_input",
    ] {
        let message = format!("espera {kind}");
        let (status, _) = d
            .call(
                "POST",
                "/v1/event",
                Some(
                    &json!({
                        "session_id": "s1",
                        "cwd": "/p/alpha",
                        "hook_event": "Notification",
                        "notification_type": kind,
                        "message": message,
                    })
                    .to_string(),
                ),
            )
            .await;
        assert_eq!(status, 202, "{kind}");
        assert_eq!(session_snippet(&d).await, json!(message), "{kind}");
    }
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn stored_snippet_uses_visible_escapes() {
    let d = Daemon::start("snippet-visible", config(30)).await;
    let raw = "x\n\u{0007}\u{2028}\u{2029}\u{061c}\u{00a0}\u{034f}y";
    let escaped = "x\\n\\u{07}\\u{2028}\\u{2029}\\u{061c}\\u{00a0}\\u{034f}y";
    let (status, _) = d
        .call(
            "POST",
            "/v1/event",
            Some(
                &json!({
                    "session_id": "s1",
                    "cwd": "/p/alpha",
                    "hook_event": "Stop",
                    "last_assistant_message": raw,
                })
                .to_string(),
            ),
        )
        .await;
    assert_eq!(status, 202);
    assert_eq!(session_snippet(&d).await, json!(escaped));

    let (status, _) = d
        .call(
            "POST",
            "/v1/event",
            Some(
                &json!({
                    "session_id": "s1",
                    "cwd": "/p/alpha",
                    "hook_event": "Notification",
                    "notification_type": "idle_prompt",
                    "message": raw,
                })
                .to_string(),
            ),
        )
        .await;
    assert_eq!(status, 202);
    assert_eq!(session_snippet(&d).await, json!(escaped));
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn user_prompt_submit_clears_snippet() {
    let d = Daemon::start("snippet-clear", config(30)).await;
    d.call(
        "POST",
        "/v1/event",
        Some(
            &json!({
                "session_id": "s1",
                "cwd": "/p/alpha",
                "hook_event": "Stop",
                "last_assistant_message": "pronto",
            })
            .to_string(),
        ),
    )
    .await;
    d.wait_shown(1, Duration::from_secs(2)).await;
    assert_eq!(session_snippet(&d).await, json!("pronto"));

    let (status, _) = d
        .call(
            "POST",
            "/v1/event",
            Some(
                &json!({
                    "session_id": "s1",
                    "cwd": "/p/alpha",
                    "hook_event": "UserPromptSubmit",
                })
                .to_string(),
            ),
        )
        .await;
    assert_eq!(status, 202);
    assert_eq!(session_snippet(&d).await, Value::Null);
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn unauthenticated_stream_leaks_nothing() {
    let d = Daemon::start("stream-leak", config(30)).await;
    let addr = d.addr;
    let first = tokio::spawn(async move {
        let auth = format!("Bearer {TOKEN}");
        http(
            addr,
            "POST",
            "/v1/permission",
            Some(&auth),
            Some(&permission_json(
                "s1",
                "/p/secret-cwd",
                "leak-marker-cmd",
                false,
            )),
        )
        .await
    });
    let id = pending_id(&d).await;
    let (status, body) = tokio::time::timeout(
        Duration::from_secs(2),
        http(d.addr, "GET", "/v1/stream", None, None),
    )
    .await
    .expect("GET /v1/stream without a token hung; auth must reject it before holding the socket");
    assert_eq!(status, 401, "{body}");
    assert!(!body.contains("leak-marker-cmd"), "{body}");
    assert!(!body.contains("secret-cwd"), "{body}");
    assert!(!body.contains(&id), "{body}");

    let addr = d.addr;
    let second = tokio::spawn(async move {
        let auth = format!("Bearer {TOKEN}");
        http(
            addr,
            "POST",
            "/v1/permission",
            Some(&auth),
            Some(&permission_json("s2", "/p/other", "next-marker-cmd", false)),
        )
        .await
    });
    let shown = d.wait_shown(2, Duration::from_secs(1)).await;
    d.fake.click(shown[0].0, "deny");
    d.fake.click(shown[1].0, "deny");
    assert_eq!(first.await.unwrap().0, 200);
    assert_eq!(second.await.unwrap().0, 200);
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn always_on_unsandboxed_bash_is_409() {
    let d = Daemon::start("always-sandbox", config(30)).await;
    let addr = d.addr;
    let hook = tokio::spawn(async move {
        let auth = format!("Bearer {TOKEN}");
        http(
            addr,
            "POST",
            "/v1/permission",
            Some(&auth),
            Some(&bash_request("s1", "ls", true)),
        )
        .await
    });
    let id = pending_id(&d).await;
    let (status, body) = d
        .call(
            "POST",
            &format!("/v1/requests/{id}/decision"),
            Some(r#"{"action":"always"}"#),
        )
        .await;
    assert_eq!(status, 409, "{body}");
    assert_eq!(pending_id(&d).await, id);
    let shown = d.wait_shown(1, Duration::from_secs(2)).await;
    d.fake.click(shown[0].0, "deny");
    assert_eq!(hook.await.unwrap().0, 200);

    let addr = d.addr;
    let hook = tokio::spawn(async move {
        let auth = format!("Bearer {TOKEN}");
        http(
            addr,
            "POST",
            "/v1/permission",
            Some(&auth),
            Some(&bash_request("s1", "ls", false)),
        )
        .await
    });
    let id = pending_id(&d).await;
    let (status, body) = d
        .call(
            "POST",
            &format!("/v1/requests/{id}/decision"),
            Some(r#"{"action":"always"}"#),
        )
        .await;
    assert_eq!(status, 200, "{body}");
    let (hook_status, hook_body) = hook.await.unwrap();
    assert_eq!(hook_status, 200, "{hook_body}");
    assert!(hook_body.contains("allow"), "{hook_body}");
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn concurrent_decisions_one_wins() {
    let d = Daemon::start("concurrent-decision", config(30)).await;
    let addr = d.addr;
    let hook = tokio::spawn(async move {
        let auth = format!("Bearer {TOKEN}");
        http(
            addr,
            "POST",
            "/v1/permission",
            Some(&auth),
            Some(&permission_json("s1", "/p/a", "ls", true)),
        )
        .await
    });
    let id = pending_id(&d).await;
    let path = format!("/v1/requests/{id}/decision");
    let auth = format!("Bearer {TOKEN}");
    let approve = http(
        d.addr,
        "POST",
        &path,
        Some(&auth),
        Some(r#"{"action":"approve"}"#),
    );
    let deny = http(
        d.addr,
        "POST",
        &path,
        Some(&auth),
        Some(r#"{"action":"deny"}"#),
    );
    let ((approve_status, _), (deny_status, _)) = tokio::join!(approve, deny);
    let statuses = [approve_status, deny_status];
    assert!(
        statuses.contains(&200) && statuses.contains(&409),
        "approve {approve_status}, deny {deny_status}"
    );
    let (hook_status, hook_body) = hook.await.unwrap();
    assert_eq!(hook_status, 200, "{hook_body}");
    let decision: Value = serde_json::from_str(&hook_body).unwrap();
    if approve_status == 200 {
        assert_eq!(decision["decision"], json!("allow"));
        assert!(decision["reason"].is_null());
    } else {
        assert_eq!(decision["decision"], json!("deny"));
        assert_eq!(
            decision["reason"],
            json!("Negado pelo usuário na notificação")
        );
    }
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn killed_widget_never_approves() {
    if let Ok(spec) = std::env::var("SENTINEL_HOLD_STREAM") {
        let (addr, ready) = spec.split_once('|').expect("addr|ready");
        hold_stream(addr, ready);
        return;
    }
    let d = Daemon::start("killed-widget", config(30)).await;
    let ready = std::env::temp_dir().join(format!(
        "sentinel-hold-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let _ = std::fs::remove_file(&ready);
    let mut child = std::process::Command::new(std::env::current_exe().unwrap())
        .arg("killed_widget_never_approves")
        .arg("--exact")
        .env(
            "SENTINEL_HOLD_STREAM",
            format!("{}|{}", d.addr, ready.display()),
        )
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let started = Instant::now();
    while !ready.exists() {
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "child never held the stream"
        );
        if let Some(status) = child.try_wait().unwrap() {
            panic!("child exited before holding the stream: {status}");
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let addr = d.addr;
    let hook = tokio::spawn(async move {
        let auth = format!("Bearer {TOKEN}");
        http(
            addr,
            "POST",
            "/v1/permission",
            Some(&auth),
            Some(&permission_json("s1", "/p/a", "ls", false)),
        )
        .await
    });
    let _id = pending_id(&d).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(
        d.fake.shown().is_empty(),
        "show while the widget process is alive: {:?}",
        d.fake.shown()
    );
    child.kill().unwrap();
    let _ = child.wait();
    let shown = d.wait_shown(1, Duration::from_secs(2)).await;
    d.fake.click(shown[0].0, "deny");
    let (status, body) = hook.await.unwrap();
    assert_eq!(status, 200, "{body}");
    assert!(!body.contains("allow"), "{body}");
    d.stop().await;
    let _ = std::fs::remove_file(&ready);
}

fn hold_stream(addr: &str, ready: &str) {
    use std::io::{Read, Write};
    let mut sock = std::net::TcpStream::connect(addr).expect("stream connect");
    let req = format!(
        "GET /v1/stream HTTP/1.1\r\nHost: 127.0.0.1\r\nAccept: text/event-stream\r\nAuthorization: Bearer {TOKEN}\r\n\r\n"
    );
    sock.write_all(req.as_bytes()).unwrap();
    let mut buf = [0u8; 512];
    let mut got = Vec::new();
    loop {
        let n = sock.read(&mut buf).unwrap_or(0);
        if n == 0 {
            return;
        }
        got.extend_from_slice(&buf[..n]);
        if got.windows(4).any(|w| w == b"\r\n\r\n") {
            std::fs::write(ready, b"up").unwrap();
            break;
        }
    }
    loop {
        if sock.read(&mut buf).unwrap_or(0) == 0 {
            return;
        }
    }
}

fn bash_request(session_id: &str, command: &str, disable_sandbox: bool) -> String {
    let mut input = json!({ "command": command });
    if disable_sandbox {
        input["dangerouslyDisableSandbox"] = json!(true);
    }
    json!({
        "session_id": session_id,
        "cwd": "/p/a",
        "hook_event": "PermissionRequest",
        "tool": "Bash",
        "input": input,
        "permission_suggestions": [{
            "type": "addRules",
            "rules": [{ "toolName": "Bash", "ruleContent": "ls" }],
            "behavior": "allow",
            "destination": "localSettings"
        }],
    })
    .to_string()
}

async fn session_snippet(d: &Daemon) -> Value {
    let (_, raw) = d.call("GET", "/v1/sessions", None).await;
    let v: Value = serde_json::from_str(&raw).unwrap();
    v["sessions"][0]["snippet"].clone()
}

async fn pending_id(d: &Daemon) -> String {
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
