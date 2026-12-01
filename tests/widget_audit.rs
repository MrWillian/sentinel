//! Adversarial checks for the widget audit (WSEC-08 and later).

mod common;

use common::*;
use serde_json::Value;
use std::time::Duration;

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
