//! Daemon HTTP surface: bind address, token check, health (P1 Daemon AC 1, 2, 11).

mod common;

use common::*;
use sentinel::config::Config;
use sentinel::daemon::server::bind;
use std::net::{IpAddr, Ipv4Addr};

#[tokio::test]
async fn bind_uses_loopback_and_configured_port() {
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let cfg = Config {
        port,
        ..Config::default()
    };
    let listener = bind(&cfg).await.unwrap();
    let addr = listener.local_addr().unwrap();
    assert_eq!(addr.ip(), IpAddr::V4(Ipv4Addr::LOCALHOST));
    assert_eq!(addr.port(), port);
}

#[tokio::test(flavor = "multi_thread")]
async fn requests_without_valid_token_get_401_and_no_side_effects() {
    let d = Daemon::start("noauth", config(30)).await;
    let perm = permission_json("s1", "/p/alpha", "rm -rf build", true);
    let event = stop_event_json("s2", "/p/beta", "done");
    let routes: [(&str, &str, Option<&str>); 5] = [
        ("GET", "/v1/health", None),
        ("GET", "/v1/sessions", None),
        ("POST", "/v1/permission", Some(&perm)),
        ("POST", "/v1/event", Some(&event)),
        ("GET", "/v1/unknown", None),
    ];
    let wrong = format!("Bearer {}", "f".repeat(64));
    let basic = format!("Basic {TOKEN}");
    let bare = TOKEN.to_string();
    let auths: [Option<&str>; 5] = [
        None,
        Some(&wrong),
        Some(&basic),
        Some(&bare),
        Some("Bearer "),
    ];
    for (method, path, body) in routes {
        for auth in auths {
            let (status, _) = http(d.addr, method, path, auth, body).await;
            assert_eq!(status, 401, "{method} {path} with {auth:?}");
        }
    }
    // Give a background notification task the chance to run, if one had been started.
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;

    // No notification, no session, no pending request, no log line.
    assert!(d.fake.shown().is_empty());
    let (status, body) = d.call("GET", "/v1/sessions", None).await;
    assert_eq!(status, 200);
    let v: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(v["sessions"], serde_json::json!([]));
    assert!(d.log_lines().is_empty());
}

#[tokio::test]
async fn health_returns_200_with_token() {
    let d = Daemon::start("health", config(30)).await;
    let (status, _) = d.call("GET", "/v1/health", None).await;
    assert_eq!(status, 200);
    d.stop().await;
}
