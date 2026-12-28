//! The `sentinel.js` plugin, run by `node` against a fake opencode context and a
//! fake daemon on 127.0.0.1 (AGE-06, AGE-14). The context has the shapes
//! measured on the real server: event bodies in `data`, and `session.get`
//! answering with `location.directory`.

mod common;

use common::opencode_plugin::Plugin;
use common::*;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::Mutex;

/// Answer of the fake daemon to one post; `None` holds the request open.
type Answer = fn(&Value) -> Option<Value>;

struct FakeDaemon {
    port: u16,
    bodies: Arc<Mutex<Vec<Value>>>,
    auth: Arc<Mutex<Vec<String>>>,
}

async fn fake_daemon(answer: Answer) -> FakeDaemon {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let bodies = Arc::new(Mutex::new(Vec::new()));
    let auth = Arc::new(Mutex::new(Vec::new()));
    let (seen, tokens) = (bodies.clone(), auth.clone());
    tokio::spawn(async move {
        loop {
            let (mut socket, _) = listener.accept().await.unwrap();
            let (seen, tokens) = (seen.clone(), tokens.clone());
            tokio::spawn(async move {
                let mut raw = Vec::new();
                let mut chunk = [0u8; 4096];
                let body = loop {
                    let n = socket.read(&mut chunk).await.unwrap_or(0);
                    if n == 0 {
                        return;
                    }
                    raw.extend_from_slice(&chunk[..n]);
                    let text = String::from_utf8_lossy(&raw).into_owned();
                    let Some((head, body)) = text.split_once("\r\n\r\n") else {
                        continue;
                    };
                    let head = head.to_ascii_lowercase();
                    let length: usize = head
                        .split("content-length:")
                        .nth(1)
                        .and_then(|l| l.lines().next())
                        .and_then(|l| l.trim().parse().ok())
                        .unwrap_or(0);
                    if body.len() >= length {
                        assert!(head.starts_with("post /v1/agents/opencode/event "));
                        let bearer = head
                            .split("authorization: bearer ")
                            .nth(1)
                            .and_then(|l| l.lines().next())
                            .unwrap_or_default()
                            .to_string();
                        tokens.lock().await.push(bearer);
                        break serde_json::from_str::<Value>(body).unwrap();
                    }
                };
                seen.lock().await.push(body.clone());
                match answer(&body) {
                    Some(reply) => {
                        let reply = reply.to_string();
                        let response = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",
                            reply.len()
                        );
                        let _ = socket.write_all(response.as_bytes()).await;
                    }
                    None => std::future::pending::<()>().await,
                }
            });
        }
    });
    FakeDaemon { port, bodies, auth }
}

fn started(session: &str) -> Value {
    json!({ "id": format!("evt_start_{session}"), "type": "session.execution.started",
            "data": { "sessionID": session } })
}

fn asked(id: &str) -> Value {
    json!({ "id": format!("evt_{id}"), "type": "permission.asked",
            "data": { "id": id, "sessionID": "ses_a", "action": "shell",
                      "resources": ["ls"], "save": ["ls *"] } })
}

fn posted_requests(bodies: &[Value]) -> Vec<String> {
    let mut ids: Vec<String> = bodies
        .iter()
        .filter(|b| b["event"]["type"] == "permission.asked")
        .map(|b| b["event"]["data"]["id"].as_str().unwrap().to_string())
        .collect();
    ids.sort();
    ids
}

#[tokio::test(flavor = "multi_thread")]
async fn plugin_drops_the_event_silently_without_daemon() {
    // A port nobody listens on.
    let port = TcpListener::bind("127.0.0.1:0")
        .await
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let events = json!([started("ses_a"), asked("per_a"), started("ses_b")]);
    let plugin = Plugin::start("plugin-down", port, json!({ "streams": [events] })).await;
    plugin.wait_line(json!({ "consumed": 3 })).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(plugin.replies().await.is_empty());
    let lines = plugin.lines.lock().await.clone();
    assert!(lines.iter().all(Value::is_object), "it printed: {lines:?}");
    assert_eq!(plugin.stop().await, "");
}

#[tokio::test(flavor = "multi_thread")]
async fn plugin_relists_pending_permissions_on_reconnect_without_duplicates() {
    // The daemon keeps every request open, as while nobody has decided.
    let daemon =
        fake_daemon(|body| (body["event"]["type"] != "permission.asked").then(|| json!({}))).await;
    let data = |id: &str| asked(id)["data"].clone();
    let scenario = json!({
        // The first stream ends after the first request: the plugin reconnects.
        "streams": [[started("ses_a"), asked("per_a")], []],
        "pending": [data("per_a"), data("per_b")],
    });
    let plugin = Plugin::start("plugin-relist", daemon.port, scenario).await;
    let start = Instant::now();
    while posted_requests(&daemon.bodies.lock().await).len() < 2 {
        assert!(start.elapsed() < Duration::from_secs(10), "never relisted");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    tokio::time::sleep(Duration::from_millis(300)).await;
    let bodies = daemon.bodies.lock().await.clone();
    assert_eq!(posted_requests(&bodies), ["per_a", "per_b"]);
    // The envelope carries what the event does not.
    let relisted = bodies
        .iter()
        .find(|b| b["event"]["data"]["id"] == "per_b")
        .unwrap();
    assert_eq!(relisted["directory"], "/p/demo");
    assert!(relisted["agent_pid"].as_u64().unwrap() > 0);
    assert!(relisted["agent_starttime"].as_u64().unwrap() > 0);
    assert!(daemon.auth.lock().await.iter().all(|t| t == TOKEN));
    assert_eq!(plugin.stop().await, "");
}

#[tokio::test(flavor = "multi_thread")]
async fn plugin_does_not_reply_when_the_decision_is_null() {
    let daemon = fake_daemon(|body| {
        Some(match body["event"]["data"]["id"].as_str() {
            Some("per_null") => json!({ "decision": null }),
            _ => json!({ "decision": "once" }),
        })
    })
    .await;
    // The second request is the control: its reply proves replies are seen.
    let events = json!([asked("per_null"), asked("per_yes")]);
    let plugin = Plugin::start("plugin-null", daemon.port, json!({ "streams": [events] })).await;
    let reply = json!({ "sessionID": "ses_a", "requestID": "per_yes", "decision": "once" });
    plugin.wait_line(json!({ "reply": reply })).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(plugin.replies().await, [reply]);
    assert_eq!(plugin.stop().await, "");
}

/// The summary of a turn is the text of its `session.text.ended`, here the real
/// event of opencode 2.6.7, and it ends with the turn.
#[tokio::test(flavor = "multi_thread")]
async fn plugin_sends_the_turn_text_with_its_stop_and_not_with_the_next() {
    let ended: Value = serde_json::from_str(include_str!(
        "fixtures/agents/opencode/2.6.7/session.text.ended.json"
    ))
    .unwrap();
    let session = ended["data"]["sessionID"].as_str().unwrap().to_string();
    let text = "Pronto.\n\nTudo certo.";
    assert_eq!(ended["data"]["text"], text);
    let turn = |id: &str, kind: &str| {
        json!({ "id": id, "type": format!("session.execution.{kind}"),
                "data": { "sessionID": session } })
    };
    // The second turn says nothing before it ends.
    let events = json!([
        turn("evt_1", "started"),
        ended,
        turn("evt_2", "succeeded"),
        turn("evt_3", "started"),
        turn("evt_4", "succeeded"),
    ]);
    let daemon = fake_daemon(|_| Some(json!({}))).await;
    let plugin = Plugin::start("plugin-text", daemon.port, json!({ "streams": [events] })).await;
    plugin.wait_line(json!({ "consumed": 5 })).await;

    let bodies = daemon.bodies.lock().await.clone();
    let sent: Vec<(&str, Option<&str>)> = bodies
        .iter()
        .map(|b| (b["event"]["id"].as_str().unwrap(), b["text"].as_str()))
        .collect();
    // The text event itself is not forwarded.
    assert_eq!(
        sent,
        [
            ("evt_1", None),
            ("evt_2", Some(text)),
            ("evt_3", None),
            ("evt_4", None),
        ]
    );
    assert_eq!(plugin.stop().await, "");
}

fn proc_table_line(port: u16, uid: u32) -> String {
    format!(
        "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode\n\
           0: 0100007F:{port:04X} 00000000:0000 0A 00000000:00000000 00:00000000 00000000  {uid} 0 12345 1\n"
    )
}

fn write_proc_table(tag: &str, contents: &str) -> std::path::PathBuf {
    let root = temp_paths(tag).home;
    std::fs::create_dir_all(&root).unwrap();
    let path = root.join("tcp");
    std::fs::write(&path, contents).unwrap();
    path
}

#[tokio::test(flavor = "multi_thread")]
async fn plugin_checks_the_listener_owner_before_reading_the_token() {
    let uid = unsafe { libc::geteuid() };

    // A fake /proc/net/tcp naming the listener as ours: the plugin sends the token.
    let daemon = fake_daemon(|_| Some(json!({}))).await;
    let table = write_proc_table("proc-own-uid", &proc_table_line(daemon.port, uid));
    let plugin = Plugin::start_with_proc_table(
        "plugin-proc-own-uid",
        daemon.port,
        json!({ "streams": [[started("ses_a")]], "procNetTcp": table }),
    )
    .await;
    plugin.wait_line(json!({ "consumed": 1 })).await;
    let start = Instant::now();
    while daemon.bodies.lock().await.is_empty() {
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "no request arrived"
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(
        daemon.bodies.lock().await[0]["event"]["type"],
        "session.execution.started"
    );
    assert_eq!(*daemon.auth.lock().await, vec![TOKEN.to_string()]);
    assert_eq!(plugin.stop().await, "");

    // The other three cases must return null without opening the token file.
    let bodies_before = daemon.bodies.lock().await.len();
    let cases = [
        ("other-uid", Some(daemon.port), uid.wrapping_add(1), false),
        ("free-port", None, uid, false),
        ("unreadable", Some(daemon.port), uid, true),
    ];
    for (index, (tag, bound_port, listener_uid, unreadable)) in cases.into_iter().enumerate() {
        let port = bound_port.unwrap_or_else(|| {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            listener.local_addr().unwrap().port()
        });
        let path = if unreadable {
            let dir = temp_paths(&format!("proc-unreadable-{index}")).home;
            std::fs::create_dir_all(&dir).unwrap();
            dir
        } else {
            let table = if bound_port.is_some() {
                proc_table_line(port, listener_uid)
            } else {
                "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode\n".to_string()
            };
            write_proc_table(&format!("proc-{tag}"), &table)
        };
        let scenario = json!({
            "streams": [[started("ses_a")]],
            "procNetTcp": path,
        });
        let plugin = Plugin::start_with_fifo_token(&format!("plugin-{tag}"), port, scenario).await;
        plugin
            .wait_line_within(json!({ "consumed": 1 }), Duration::from_secs(3))
            .await;
        assert!(plugin.replies().await.is_empty(), "{tag}");
        assert_eq!(daemon.bodies.lock().await.len(), bodies_before, "{tag}");
        assert_eq!(*daemon.auth.lock().await, vec![TOKEN.to_string()], "{tag}");
        assert_eq!(plugin.stop().await, "", "{tag}");
    }
}
