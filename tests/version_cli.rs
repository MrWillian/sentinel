//! `sentinel version` against local servers (PROD-32, PROD-33, PROD-34, PROD-38, PROD-39).

use sentinel::version;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// Answers one request with `body`, or never answers when it is `None`; returns the URL base
/// and the request it received.
fn server(body: Option<&'static str>) -> (String, mpsc::Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut buf = [0u8; 4096];
        let n = stream.read(&mut buf).unwrap();
        tx.send(String::from_utf8_lossy(&buf[..n]).into_owned())
            .ok();
        match body {
            Some(body) => {
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
            }
            None => std::thread::sleep(Duration::from_secs(5)),
        }
    });
    (base, rx)
}

fn run(base: &str, token: Option<&str>, timeout: Duration) -> (i32, String) {
    let mut out = Vec::new();
    let code = version::run(base, token, timeout, &mut out);
    (code, String::from_utf8(out).unwrap())
}

const SECOND: Duration = Duration::from_secs(1);

#[test]
fn version_shows_installed_latest_and_update_command() {
    let installed = env!("CARGO_PKG_VERSION");
    let (base, _) = server(Some(r#"{"tag_name":"v99.0.0"}"#));
    let (code, out) = run(&base, None, SECOND);
    assert_eq!(code, 0);
    assert!(out.contains(&format!("Instalada: v{installed}")), "{out}");
    assert!(out.contains("Última publicada: v99.0.0"), "{out}");
    assert!(out.contains("Para atualizar: sentinel update"), "{out}");
    assert!(!out.contains("wget"), "{out}");

    // Same version: no update command.
    let body: &'static str =
        Box::leak(format!(r#"{{"tag_name":"v{installed}"}}"#).into_boxed_str());
    let (base, _) = server(Some(body));
    let (code, out) = run(&base, None, SECOND);
    assert_eq!(code, 0);
    assert!(
        out.contains(&format!("Última publicada: v{installed}")),
        "{out}"
    );
    assert!(!out.contains("Para atualizar"), "{out}");
}

#[test]
fn version_hints_sentinel_update() {
    let (base, _) = server(Some(r#"{"tag_name":"v99.0.0"}"#));
    let (code, out) = run(&base, None, SECOND);
    assert_eq!(code, 0);
    assert!(
        out.lines().any(|l| l == "Para atualizar: sentinel update"),
        "{out}"
    );
    assert!(!out.contains(version::UPDATE_COMMAND), "{out}");
}

#[test]
fn version_does_not_offer_an_older_release() {
    // Compared as numbers: 0.0.9 is older than 0.1.0, and 0.10.0 would be newer than 0.9.0.
    for tag in ["v0.0.9", "v0.0.0", "nightly"] {
        let body: &'static str = Box::leak(format!(r#"{{"tag_name":"{tag}"}}"#).into_boxed_str());
        let (base, _) = server(Some(body));
        let (code, out) = run(&base, None, SECOND);
        assert_eq!(code, 0);
        assert!(out.contains(&format!("Última publicada: {tag}")), "{out}");
        assert!(!out.contains("Para atualizar"), "{tag}: {out}");
    }
}

#[test]
fn version_survives_failure_and_timeout() {
    let installed = env!("CARGO_PKG_VERSION");
    // Nothing listens.
    let closed = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", closed.local_addr().unwrap());
    drop(closed);
    // Answers with junk, and never answers.
    let (junk, _) = server(Some("not json"));
    let (silent, _) = server(None);
    let start = Instant::now();
    for base in [base, junk, silent] {
        let (code, out) = run(&base, None, Duration::from_millis(400));
        assert_eq!(code, 0, "{base}");
        assert!(out.contains(&format!("Instalada: v{installed}")), "{out}");
        assert!(out.contains("Não foi possível consultar"), "{out}");
        assert!(!out.contains("Para atualizar"), "{out}");
    }
    assert!(start.elapsed() < Duration::from_secs(4));
    // The real limit is the one the spec states.
    assert_eq!(version::TIMEOUT, Duration::from_secs(5));
}

#[test]
fn only_version_talks_to_github() {
    fn scan(dir: &Path, hits: &mut Vec<String>) {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                scan(&path, hits);
            } else if path.extension().is_some_and(|e| e == "rs") {
                let text = std::fs::read_to_string(&path).unwrap();
                // Case-insensitive, and the name alone (a URL built in pieces still has it); only the
                // name of the token variable may appear elsewhere.
                if text
                    .replace("GITHUB_TOKEN", "")
                    .to_lowercase()
                    .contains("github")
                {
                    hits.push(path.file_name().unwrap().to_string_lossy().into_owned());
                }
            }
        }
    }
    let mut hits = Vec::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    scan(&root.join("src"), &mut hits);
    scan(&root.join("widget/src"), &mut hits);
    hits.sort();
    assert_eq!(hits, ["version.rs"]);
}

#[test]
fn version_sends_the_token_when_set() {
    let (base, request) = server(Some(r#"{"tag_name":"v99.0.0"}"#));
    run(&base, Some("tok-123"), SECOND);
    let request = request.recv_timeout(SECOND).unwrap().to_lowercase();
    assert!(
        request.contains("authorization: bearer tok-123"),
        "{request}"
    );

    let (base, request) = server(Some(r#"{"tag_name":"v99.0.0"}"#));
    run(&base, None, SECOND);
    let request = request.recv_timeout(SECOND).unwrap().to_lowercase();
    assert!(!request.contains("authorization"), "{request}");
}

#[test]
fn version_never_prints_the_token() {
    let token = "tok-secret-456";
    let closed = TcpListener::bind("127.0.0.1:0").unwrap();
    let dead = format!("http://{}", closed.local_addr().unwrap());
    drop(closed);
    let (ok, _) = server(Some(r#"{"tag_name":"v99.0.0"}"#));
    let (junk, _) = server(Some("not json"));
    for base in [ok, junk, dead] {
        let (_, out) = run(&base, Some(token), SECOND);
        assert!(!out.contains(token), "{out}");
    }
}
