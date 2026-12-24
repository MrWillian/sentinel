//! `POST` the user's decision and the session actions (WID-13, WID-17).

use sentinel::config::{Config, Paths};
use sentinel::portcheck::{self, Ownership};
use sentinel::protocol::IntegrationInfo;
use sentinel::token;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Ok,
    AlreadyResolved,
    Failed,
    /// The port is not owned by this user, or nothing is listening. Nothing was sent.
    Down,
}

pub fn decide(paths: &Paths, cfg: &Config, id: &str, action: &str) -> Outcome {
    let body = serde_json::json!({ "action": action }).to_string();
    post_with(
        paths,
        cfg,
        &format!("/v1/requests/{id}/decision"),
        Some(body),
        owner_of_port,
    )
}

pub fn open(paths: &Paths, cfg: &Config, session: &str) -> Outcome {
    post_with(
        paths,
        cfg,
        &format!("/v1/sessions/{session}/open"),
        None,
        owner_of_port,
    )
}

pub fn seen(paths: &Paths, cfg: &Config, id: &str) -> Outcome {
    post_with(
        paths,
        cfg,
        &format!("/v1/requests/{id}/seen"),
        None,
        owner_of_port,
    )
}

/// `GET /v1/integrations`, or `None` when the daemon is down or refuses the token.
pub fn integrations(paths: &Paths, cfg: &Config) -> Option<Vec<IntegrationInfo>> {
    if owner_of_port(cfg.port) != Ownership::Mine {
        return None;
    }
    let bearer = token::read(paths).ok()?;
    let url = format!("http://127.0.0.1:{}/v1/integrations", cfg.port);
    let body = ureq::AgentBuilder::new()
        .timeout_connect(std::time::Duration::from_secs(2))
        .timeout_read(std::time::Duration::from_secs(2))
        .build()
        .get(&url)
        .set("Authorization", &format!("Bearer {bearer}"))
        .call()
        .ok()?
        .into_string()
        .ok()?;
    serde_json::from_str(&body).ok()
}

pub fn dismiss(paths: &Paths, cfg: &Config, session: &str) -> Outcome {
    post_with(
        paths,
        cfg,
        &format!("/v1/sessions/{session}/dismiss"),
        None,
        owner_of_port,
    )
}

fn owner_of_port(port: u16) -> Ownership {
    portcheck::check(port).unwrap_or(Ownership::Absent)
}

fn post_with(
    paths: &Paths,
    cfg: &Config,
    path: &str,
    body: Option<String>,
    check: impl Fn(u16) -> Ownership,
) -> Outcome {
    if check(cfg.port) != Ownership::Mine {
        return Outcome::Down;
    }
    let Ok(bearer) = token::read(paths) else {
        return Outcome::Failed;
    };
    let url = format!("http://127.0.0.1:{}{path}", cfg.port);
    let request = ureq::AgentBuilder::new()
        .timeout_connect(std::time::Duration::from_secs(2))
        .timeout_read(std::time::Duration::from_secs(2))
        .build()
        .post(&url)
        .set("Authorization", &format!("Bearer {bearer}"));
    let result = match body {
        Some(body) => request
            .set("Content-Type", "application/json")
            .send_string(&body),
        None => request.call(),
    };
    match result {
        Ok(response) => map_status(response.status()),
        Err(ureq::Error::Status(code, _)) => map_status(code),
        Err(_) => Outcome::Failed,
    }
}

fn map_status(code: u16) -> Outcome {
    if (200..300).contains(&code) {
        Outcome::Ok
    } else if code == 409 {
        Outcome::AlreadyResolved
    } else {
        Outcome::Failed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sentinel::config::{Config, Paths};
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::thread;

    fn temp_paths(tag: &str) -> Paths {
        let home = std::env::temp_dir().join(format!("sentinel-api-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join(".config/sentinel")).unwrap();
        let paths = Paths::from_vars(Some(home.to_str().unwrap()), None, None);
        std::fs::write(paths.token_file(), "sekret").unwrap();
        paths
    }

    /// Accepts one request and answers `status`. Returns the raw HTTP request.
    ///
    /// After the header block the body is read by its `Content-Length` with the
    /// existing read timeout: a single non-blocking pass could see the headers
    /// first and miss a body still in flight (1 in 40 on this machine).
    fn once(status: u16) -> (u16, thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let handle = thread::spawn(move || {
            let (mut sock, _) = listener.accept().unwrap();
            sock.set_read_timeout(Some(std::time::Duration::from_secs(2)))
                .unwrap();
            let mut buf = Vec::new();
            let mut tmp = [0u8; 1024];
            let head_end = loop {
                if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                    break pos + 4;
                }
                let n = sock.read(&mut tmp).unwrap_or(0);
                if n == 0 {
                    break buf.len();
                }
                buf.extend_from_slice(&tmp[..n]);
            };
            let length: usize = String::from_utf8_lossy(&buf[..head_end])
                .lines()
                .find_map(|line| {
                    let (name, value) = line.split_once(':')?;
                    name.eq_ignore_ascii_case("content-length")
                        .then(|| value.trim().parse().ok())?
                })
                .unwrap_or(0);
            while buf.len() < head_end + length {
                let n = sock.read(&mut tmp).unwrap_or(0);
                if n == 0 {
                    break;
                }
                buf.extend_from_slice(&tmp[..n]);
            }
            let response =
                format!("HTTP/1.1 {status} X\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
            sock.write_all(response.as_bytes()).unwrap();
            String::from_utf8(buf).unwrap()
        });
        (port, handle)
    }

    #[test]
    fn posts_decision_body_and_bearer() {
        let paths = temp_paths("decide");
        let (port, server) = once(200);
        let outcome = decide(
            &paths,
            &Config {
                port,
                ..Config::default()
            },
            "r1",
            "deny",
        );
        assert_eq!(outcome, Outcome::Ok);
        let raw = server.join().unwrap();
        assert!(raw.starts_with("POST /v1/requests/r1/decision "), "{raw}");
        assert!(raw.contains("Authorization: Bearer sekret"), "{raw}");
        assert!(raw.contains("{\"action\":\"deny\"}"), "{raw}");
        let _ = std::fs::remove_dir_all(&paths.home);
    }

    /// `once()` is the reader under test: the request is written in two writes
    /// with a pause between the header block and the body. The old helper broke
    /// out of the loop on the header block and returned the headers alone.
    #[test]
    fn the_raw_request_helper_waits_for_the_whole_body() {
        let (port, server) = once(200);
        let mut sock = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        let body = r#"{"action":"deny"}"#;
        sock.write_all(
            format!(
                "POST /v1/requests/r1/decision HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n",
                body.len()
            )
            .as_bytes(),
        )
        .unwrap();
        sock.flush().unwrap();
        thread::sleep(std::time::Duration::from_millis(120));
        sock.write_all(body.as_bytes()).unwrap();
        sock.flush().unwrap();
        let raw = server.join().unwrap();
        assert!(raw.contains(body), "body lost by the reader: {raw}");
    }

    #[test]
    fn conflict_is_already_resolved() {
        let paths = temp_paths("conflict");
        let (port, server) = once(409);
        let outcome = decide(
            &paths,
            &Config {
                port,
                ..Config::default()
            },
            "r9",
            "approve",
        );
        assert_eq!(outcome, Outcome::AlreadyResolved);
        let _ = server.join().unwrap();
        let _ = std::fs::remove_dir_all(&paths.home);
    }

    #[test]
    fn open_and_dismiss_use_bearer() {
        let paths = temp_paths("session");
        let (port, server) = once(202);
        let outcome = open(
            &paths,
            &Config {
                port,
                ..Config::default()
            },
            "s1",
        );
        assert_eq!(outcome, Outcome::Ok);
        let raw = server.join().unwrap();
        assert!(raw.starts_with("POST /v1/sessions/s1/open "), "{raw}");
        assert!(raw.contains("Authorization: Bearer sekret"), "{raw}");

        let (port, server) = once(200);
        let outcome = dismiss(
            &paths,
            &Config {
                port,
                ..Config::default()
            },
            "s1",
        );
        assert_eq!(outcome, Outcome::Ok);
        let raw = server.join().unwrap();
        assert!(raw.starts_with("POST /v1/sessions/s1/dismiss "), "{raw}");
        assert!(raw.contains("Authorization: Bearer sekret"), "{raw}");
        let _ = std::fs::remove_dir_all(&paths.home);
    }

    #[test]
    fn seen_conflict_is_already_resolved() {
        let paths = temp_paths("seen");
        let (port, server) = once(200);
        let outcome = seen(
            &paths,
            &Config {
                port,
                ..Config::default()
            },
            "r-1",
        );
        assert_eq!(outcome, Outcome::Ok);
        let raw = server.join().unwrap();
        assert!(raw.starts_with("POST /v1/requests/r-1/seen "), "{raw}");
        assert!(raw.contains("Authorization: Bearer sekret"), "{raw}");

        let (port, server) = once(409);
        let outcome = seen(
            &paths,
            &Config {
                port,
                ..Config::default()
            },
            "r-1",
        );
        assert_eq!(outcome, Outcome::AlreadyResolved);
        let _ = server.join().unwrap();
        let _ = std::fs::remove_dir_all(&paths.home);
    }

    #[test]
    fn checks_owner_before_connecting() {
        use std::io::ErrorKind;
        use std::sync::{Arc, Mutex};

        let paths = temp_paths("mine");
        let order = Arc::new(Mutex::new(Vec::new()));
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        listener.set_nonblocking(true).unwrap();
        let probe = listener.try_clone().unwrap();
        let order_accept = Arc::clone(&order);
        let server = thread::spawn(move || {
            let (mut sock, _) = loop {
                match listener.accept() {
                    Ok(pair) => break pair,
                    Err(err) if err.kind() == ErrorKind::WouldBlock => {
                        thread::sleep(std::time::Duration::from_millis(5));
                    }
                    Err(err) => panic!("accept failed: {err}"),
                }
            };
            order_accept.lock().unwrap().push("accept");
            sock.set_read_timeout(Some(std::time::Duration::from_secs(2)))
                .unwrap();
            let mut buf = Vec::new();
            let mut tmp = [0u8; 1024];
            loop {
                let n = sock.read(&mut tmp).unwrap_or(0);
                if n == 0 {
                    break;
                }
                buf.extend_from_slice(&tmp[..n]);
                if buf.windows(4).any(|w| w == b"\r\n\r\n") {
                    break;
                }
            }
            sock.write_all(b"HTTP/1.1 200 X\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                .unwrap();
            String::from_utf8(buf).unwrap()
        });
        let order_check = Arc::clone(&order);
        let outcome = post_with(
            &paths,
            &Config {
                port,
                ..Config::default()
            },
            "/v1/requests/r1/decision",
            Some(r#"{"action":"deny"}"#.to_string()),
            move |_| {
                match probe.accept() {
                    Err(err) if err.kind() == ErrorKind::WouldBlock => {}
                    Ok(_) => {
                        panic!("a connection was waiting before the owner check returned Mine")
                    }
                    Err(err) => panic!("probe accept failed: {err}"),
                }
                assert!(
                    order_check.lock().unwrap().is_empty(),
                    "accept was recorded before the owner check"
                );
                order_check.lock().unwrap().push("check");
                Ownership::Mine
            },
        );
        assert_eq!(outcome, Outcome::Ok);
        let raw = server.join().unwrap();
        assert_eq!(
            order.lock().unwrap().as_slice(),
            ["check", "accept"],
            "the accept ran without a Mine check first"
        );
        assert!(raw.contains("Authorization: Bearer sekret"), "{raw}");
        let _ = std::fs::remove_dir_all(&paths.home);
    }

    #[test]
    fn other_or_absent_owner_sends_nothing() {
        for owner in [Ownership::Other, Ownership::Absent] {
            let paths = temp_paths(&format!("down-{owner:?}"));
            std::fs::remove_file(paths.token_file()).unwrap();
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let port = listener.local_addr().unwrap().port();
            listener.set_nonblocking(true).unwrap();
            let outcome = post_with(
                &paths,
                &Config {
                    port,
                    ..Config::default()
                },
                "/v1/requests/r1/decision",
                Some(r#"{"action":"deny"}"#.to_string()),
                move |_| owner,
            );
            assert_eq!(outcome, Outcome::Down, "{owner:?}");
            assert!(listener.accept().is_err(), "{owner:?} opened a connection");
            let _ = std::fs::remove_dir_all(&paths.home);
        }
    }
}
