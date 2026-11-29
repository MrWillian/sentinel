//! `GET /v1/sessions` carries the rendered permission text (WID-10, WID-12, WID-23).

mod common;

use common::*;
use serde_json::{json, Value};
use std::net::SocketAddr;
use std::time::Duration;
use tokio::task::JoinHandle;

fn ask(addr: SocketAddr, body: String) -> JoinHandle<(u16, String)> {
    tokio::spawn(async move {
        let auth = format!("Bearer {TOKEN}");
        http(addr, "POST", "/v1/permission", Some(&auth), Some(&body)).await
    })
}

#[tokio::test(flavor = "multi_thread")]
async fn sessions_title_and_body_match_the_notification() {
    let d = Daemon::start("fields", config(30)).await;
    let req = ask(
        d.addr,
        permission_json("s1", "/home/user/demo", "rm -rf build", true),
    );
    let shown = d.wait_shown(1, Duration::from_secs(2)).await;
    let (status, raw) = d.call("GET", "/v1/sessions", None).await;
    assert_eq!(status, 200);
    let v: Value = serde_json::from_str(&raw).unwrap();
    let session = &v["sessions"][0];
    assert_eq!(session["state"], "pede_permissao");
    assert!(session["state_since"].as_str().unwrap().ends_with('Z'));
    assert!(session["snippet"].is_null());
    let pending = &session["pending"][0];
    assert_eq!(pending["title"], shown[0].1.title);
    assert_eq!(pending["body"], shown[0].1.body);
    assert_eq!(pending["can_always"], true);
    assert!(pending["id"].as_str().unwrap().starts_with("r-"));
    assert!(pending["created_at"].as_str().unwrap().ends_with('Z'));
    d.fake.click(shown[0].0, "deny");
    let (status, _) = req.await.unwrap();
    assert_eq!(status, 200);
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn can_always_is_false_without_a_rule_and_with_sandbox_off() {
    let d = Daemon::start("canalways", config(30)).await;
    let plain = ask(d.addr, permission_json("s1", "/p/a", "ls", false));
    let sandbox = ask(
        d.addr,
        json!({
            "session_id": "s2",
            "cwd": "/p/b",
            "hook_event": "PermissionRequest",
            "tool": "Bash",
            "input": { "command": "rm -rf build", "dangerouslyDisableSandbox": true },
            "permission_suggestions": [{
                "type": "addRules",
                "rules": [{ "toolName": "Bash", "ruleContent": "rm:*" }],
                "behavior": "allow"
            }]
        })
        .to_string(),
    );
    let shown = d.wait_shown(2, Duration::from_secs(2)).await;
    let (status, raw) = d.call("GET", "/v1/sessions", None).await;
    assert_eq!(status, 200);
    let v: Value = serde_json::from_str(&raw).unwrap();
    let mut saw = 0;
    for session in v["sessions"].as_array().unwrap() {
        for pending in session["pending"].as_array().unwrap() {
            assert_eq!(pending["can_always"], false, "{pending}");
            saw += 1;
        }
    }
    assert_eq!(saw, 2);
    for (id, _) in &shown {
        d.fake.click(*id, "deny");
    }
    assert_eq!(plain.await.unwrap().0, 200);
    assert_eq!(sandbox.await.unwrap().0, 200);
    d.stop().await;
}
