//! The 200 and 4000 limits of the text to read (AD-072): the notification, what
//! the widget receives and `POST /v1/requests/{id}/decision` must agree.

mod common;

use common::*;
use serde_json::{json, Value};
use std::time::Duration;

const APPROVE_LINE: &str = "Para aprovar, responda no terminal.";

/// An MCP call whose shown text has exactly `total` characters.
fn mcp(session: &str, total: usize) -> Value {
    let overhead = json!({ "t": "" }).to_string().chars().count();
    json!({
        "session_id": session, "cwd": "/p/a", "hook_event": "PermissionRequest",
        "tool": "mcp__x__y",
        "input": { "t": "x".repeat(total - overhead) },
        "permission_suggestions": [{
            "type": "addRules", "behavior": "allow",
            "rules": [{ "toolName": "mcp__x__y" }],
        }],
    })
}

/// An opencode edit of two files whose paths plus patches, as shown, have
/// exactly `total` characters.
fn patch(session: &str, total: usize) -> Value {
    let paths = "a.txt, b.txt".len();
    // `@@\n+` shows as five characters in each patch.
    let fill = total - paths - 2 * 5;
    let file =
        |name: &str, n: usize| json!({ "file": name, "patch": format!("@@\n+{}", "x".repeat(n)) });
    json!({
        "session_id": session, "cwd": "/p/a", "hook_event": "PermissionRequest",
        "tool": "edit", "agent": "opencode",
        "input": {
            "resources": ["a.txt", "b.txt"],
            "metadata": { "files": [file("a.txt", fill / 2), file("b.txt", fill - fill / 2)] },
        },
        "permission_suggestions": [{
            "type": "addRules", "behavior": "allow",
            "rules": [{ "toolName": "edit", "ruleContent": "*" }],
        }],
    })
}

/// Opens one request and returns the notification actions and body, plus the
/// pending entry the widget gets; then answers `action` and returns the status.
async fn run(d: &Daemon, body: Value, action: &str) -> (Vec<String>, String, Value, u16) {
    let before = d.fake.shown().len();
    let addr = d.addr;
    let request = tokio::spawn(async move {
        let auth = format!("Bearer {TOKEN}");
        let body = body.to_string();
        http(addr, "POST", "/v1/permission", Some(&auth), Some(&body)).await
    });
    let shown = d.wait_shown(before + 1, Duration::from_secs(5)).await;
    let spec = &shown[before].1;
    let actions = spec.actions.iter().map(|(key, _)| key.clone()).collect();
    let (_, raw) = d.call("GET", "/v1/sessions", None).await;
    let sessions: Value = serde_json::from_str(&raw).unwrap();
    let pending = sessions["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .find_map(|s| s["pending"].as_array().unwrap().first())
        .unwrap()
        .clone();
    let route = format!("/v1/requests/{}/decision", pending["id"].as_str().unwrap());
    let decide = |action: &str| json!({ "action": action }).to_string();
    let (status, _) = d.call("POST", &route, Some(&decide(action))).await;
    if status != 200 {
        let (deny, _) = d.call("POST", &route, Some(&decide("deny"))).await;
        assert_eq!(deny, 200);
    }
    request.await.unwrap();
    (actions, spec.body.clone(), pending, status)
}

async fn check(tag: &str, make: fn(&str, usize) -> Value, total: usize) {
    let d = Daemon::start(tag, config(120)).await;
    let in_notification = total <= 200;
    let in_widget = total <= 4000;
    for (n, action) in ["approve", "always", "deny"].into_iter().enumerate() {
        let body = make(&format!("s{n}"), total);
        let (actions, text, pending, status) = run(&d, body, action).await;
        let at = format!("{tag} {total} {action}");

        let expected: &[&str] = if in_notification {
            &["approve", "deny", "always"]
        } else {
            &["deny"]
        };
        assert_eq!(actions, expected, "{at}");
        assert_eq!(text.contains("Sempre permitir: "), in_notification, "{at}");
        assert_eq!(
            text.contains("no widget ou no terminal."),
            !in_notification && in_widget,
            "{at}: {text}"
        );
        assert_eq!(text.contains(APPROVE_LINE), !in_widget, "{at}: {text}");

        assert_eq!(pending["can_approve"], in_widget, "{at}");
        assert_eq!(pending["can_always"], in_widget, "{at}");
        assert_eq!(pending["always_rule"].is_string(), in_widget, "{at}");
        let widget = pending["body"].as_str().unwrap();
        let subject = pending["subject"].as_str().unwrap();
        let filled = widget.chars().filter(|c| *c == 'x').count();
        assert_eq!(widget.contains(APPROVE_LINE), !in_widget, "{at}");
        if in_widget {
            assert!(!widget.contains('…'), "{at}: {widget}");
            // Everything but the few characters of structure is filler.
            assert!(filled >= total - 30, "{at}: {filled}");
        } else {
            assert!(widget.contains('…'), "{at}");
            assert!(widget.chars().count() < 600, "{at}: {widget}");
            assert!(subject.chars().count() <= 200, "{at}");
        }

        let accepted = action == "deny" || in_widget;
        assert_eq!(status, if accepted { 200 } else { 409 }, "{at}");
    }
    d.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn mcp_call_at_the_notification_and_terminal_limits() {
    for total in [200, 201, 4000, 4001] {
        check("limit-mcp", mcp, total).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn opencode_patch_at_the_notification_and_terminal_limits() {
    for total in [200, 201, 4000, 4001] {
        check("limit-patch", patch, total).await;
    }
}
