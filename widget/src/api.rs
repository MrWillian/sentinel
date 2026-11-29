//! `POST` the user's decision and the session actions (WID-13, WID-17).

use sentinel::config::{Config, Paths};
use sentinel::token;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Ok,
    AlreadyResolved,
    Failed,
}

pub fn decide(paths: &Paths, cfg: &Config, id: &str, action: &str) -> Outcome {
    let body = serde_json::json!({ "action": action }).to_string();
    post(
        paths,
        cfg,
        &format!("/v1/requests/{id}/decision"),
        Some(body),
    )
}

pub fn open(paths: &Paths, cfg: &Config, session: &str) -> Outcome {
    post(paths, cfg, &format!("/v1/sessions/{session}/open"), None)
}

pub fn dismiss(paths: &Paths, cfg: &Config, session: &str) -> Outcome {
    post(paths, cfg, &format!("/v1/sessions/{session}/dismiss"), None)
}

fn post(paths: &Paths, cfg: &Config, path: &str, body: Option<String>) -> Outcome {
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
    fn once(status: u16) -> (u16, thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let handle = thread::spawn(move || {
            let (mut sock, _) = listener.accept().unwrap();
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
                    // A short body may still be in flight. Read what is already buffered.
                    sock.set_nonblocking(true).ok();
                    while let Ok(n) = sock.read(&mut tmp) {
                        if n == 0 {
                            break;
                        }
                        buf.extend_from_slice(&tmp[..n]);
                    }
                    break;
                }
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
}
