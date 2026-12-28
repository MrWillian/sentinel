//! `sentinel status`: sessions and pending requests from the daemon (RF-18).

use crate::config::{Config, Paths};
use crate::portcheck::{self, Ownership};
use crate::protocol::{IntegrationInfo, SessionsResponse};
use crate::render::{truncate, visible, LIMIT};
use crate::token;
use std::io::{self, Write};
use std::time::Duration;

/// Prints the daemon's sessions to `out`; "daemon parado" and 1 when it cannot be reached.
pub fn run(paths: &Paths, cfg: &Config, out: impl Write) -> i32 {
    run_with(paths, cfg, out, portcheck::check)
}

fn run_with(
    paths: &Paths,
    cfg: &Config,
    mut out: impl Write,
    check: impl FnOnce(u16) -> io::Result<Ownership>,
) -> i32 {
    // Same AD-008 window as the hook: uid check, then HTTP.
    match check(cfg.port) {
        Ok(Ownership::Mine) => {}
        Ok(Ownership::Other) => {
            let _ = writeln!(out, "porta {} pertence a outro usuário", cfg.port);
            return 1;
        }
        Ok(Ownership::Absent) | Err(_) => {
            let _ = writeln!(out, "daemon parado");
            return 1;
        }
    }
    let Some((resp, integrations)) = fetch(paths, cfg) else {
        let _ = writeln!(out, "daemon parado");
        return 1;
    };
    let _ = write!(out, "{}", format_with_integrations(&resp, &integrations));
    0
}

fn fetch(paths: &Paths, cfg: &Config) -> Option<(SessionsResponse, Vec<IntegrationInfo>)> {
    let token = token::read(paths).ok()?;
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(2))
        .build();
    let auth = format!("Bearer {token}");
    let body = agent
        .get(&format!("http://127.0.0.1:{}/v1/sessions", cfg.port))
        .set("Authorization", &auth)
        .call()
        .ok()?
        .into_string()
        .ok()?;
    let sessions = serde_json::from_str(&body).ok()?;
    // An older daemon has no /v1/integrations; the sessions still answer.
    let integrations = agent
        .get(&format!("http://127.0.0.1:{}/v1/integrations", cfg.port))
        .set("Authorization", &auth)
        .call()
        .ok()
        .and_then(|response| response.into_string().ok())
        .and_then(|body| serde_json::from_str(&body).ok())
        .unwrap_or_default();
    Some((sessions, integrations))
}

fn format(resp: &SessionsResponse) -> String {
    if resp.sessions.is_empty() {
        return "Nenhuma sessão ativa.\n".to_string();
    }
    let mut s = String::new();
    for session in &resp.sessions {
        s.push_str(&format!(
            "{}\n  diretório: {}\n  último evento: {}\n  pendentes: {}\n",
            session.name,
            visible(&session.cwd).concat(),
            visible(&session.last_event).concat(),
            session.pending.len()
        ));
        for p in &session.pending {
            let tool = visible(&p.tool).concat();
            let subject = truncate(&visible(&p.subject).concat(), LIMIT);
            if session.observe_only || !p.can_decide {
                match session.observe_reason.as_deref() {
                    Some(reason) => s.push_str(&format!(
                        "  - {}: {} (só se responde no terminal: {})\n",
                        tool,
                        subject,
                        visible(reason).concat()
                    )),
                    None => s.push_str(&format!(
                        "  - {}: {} (só se responde no terminal)\n",
                        tool, subject
                    )),
                }
            } else {
                s.push_str(&format!("  - {}: {}\n", tool, subject));
            }
        }
    }
    s
}

fn format_with_integrations(resp: &SessionsResponse, integrations: &[IntegrationInfo]) -> String {
    let mut s = format(resp);
    for note in integrations {
        s.push_str(&format!(
            "integração {}: eventos não reconhecidos desde {}\n",
            note.agent, note.since
        ));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Paths;
    use std::net::TcpListener;

    fn temp_paths(tag: &str) -> Paths {
        let root =
            std::env::temp_dir().join(format!("sentinel-status-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        Paths::from_vars(Some(root.to_str().unwrap()), None, None)
    }

    #[test]
    fn status_reports_port_of_other_user() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let paths = temp_paths("other-uid");
        std::fs::create_dir_all(&paths.config_dir).unwrap();
        std::fs::write(paths.token_file(), "test-token").unwrap();
        let cfg = Config {
            port,
            timeout_secs: 1,
            session_ttl_mins: 60,
        };
        let mut out = Vec::new();
        let code = run_with(&paths, &cfg, &mut out, |_| Ok(Ownership::Other));
        assert_eq!(code, 1);
        assert_eq!(
            String::from_utf8(out).unwrap(),
            format!("porta {port} pertence a outro usuário\n")
        );
        let hits = match listener.accept() {
            Ok(_) => 1,
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => 0,
            Err(e) => panic!("{e}"),
        };
        assert_eq!(hits, 0);
        let _ = std::fs::remove_dir_all(&paths.home);
    }

    #[test]
    fn status_follows_when_listener_is_mine() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let paths = temp_paths("mine-uid");
        std::fs::create_dir_all(&paths.config_dir).unwrap();
        std::fs::write(paths.token_file(), "test-token").unwrap();
        let cfg = Config {
            port,
            timeout_secs: 1,
            session_ttl_mins: 60,
        };
        let mut out = Vec::new();
        let code = run_with(&paths, &cfg, &mut out, |_| Ok(Ownership::Mine));
        assert_eq!(code, 1);
        assert_eq!(String::from_utf8(out).unwrap(), "daemon parado\n");
        let hits = match listener.accept() {
            Ok(_) => 1,
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => 0,
            Err(e) => panic!("{e}"),
        };
        assert!(hits >= 1, "Mine must open a connection to the daemon port");
        let _ = std::fs::remove_dir_all(&paths.home);
    }

    #[test]
    fn status_prints_the_same_text_for_the_new_sessions_json() {
        let old = r#"{
            "sessions": [{
                "id": "s1",
                "name": "alpha",
                "cwd": "/home/user/demo",
                "last_event": "Stop",
                "pending": [{ "tool": "Bash", "subject": "npm test" }]
            }]
        }"#;
        let new = r#"{
            "sessions": [{
                "id": "s1",
                "name": "alpha",
                "cwd": "/home/user/demo",
                "last_event": "Stop",
                "state": "terminou",
                "state_since": "2026-11-28T12:00:00Z",
                "snippet": "fim",
                "pending": [{
                    "tool": "Bash",
                    "subject": "npm test",
                    "id": "r-41",
                    "created_at": "2026-11-28T12:00:01Z",
                    "can_always": true,
                    "title": "Permissão",
                    "body": "npm test"
                }]
            }]
        }"#;
        let old: SessionsResponse = serde_json::from_str(old).unwrap();
        let new: SessionsResponse = serde_json::from_str(new).unwrap();
        let text = format(&old);
        assert_eq!(text, format(&new));
        assert_eq!(
            text,
            "alpha\n  diretório: /home/user/demo\n  último evento: Stop\n  pendentes: 1\n  - Bash: npm test\n"
        );
    }

    #[test]
    fn status_prints_the_integration_line() {
        let resp = SessionsResponse::default();
        let notes = vec![
            IntegrationInfo {
                agent: "opencode".into(),
                since: "2026-12-22T12:00:00.000Z".into(),
            },
            IntegrationInfo {
                agent: "desconhecido".into(),
                since: "2026-12-22T12:01:00.000Z".into(),
            },
        ];
        assert_eq!(
            format_with_integrations(&resp, &notes),
            "Nenhuma sessão ativa.\n\
             integração opencode: eventos não reconhecidos desde 2026-12-22T12:00:00.000Z\n\
             integração desconhecido: eventos não reconhecidos desde 2026-12-22T12:01:00.000Z\n"
        );
        assert_eq!(
            format_with_integrations(&resp, &notes[..1]),
            "Nenhuma sessão ativa.\n\
             integração opencode: eventos não reconhecidos desde 2026-12-22T12:00:00.000Z\n"
        );
    }

    #[test]
    fn status_marks_pending_that_cannot_be_decided_as_terminal_only() {
        let json = r#"{
            "sessions": [
                {
                    "id": "cursor:c1",
                    "name": "cursor-work",
                    "cwd": "/p/c",
                    "last_event": "UserPromptSubmit",
                    "state": "pede_permissao",
                    "agent": "cursor",
                    "observe_only": true,
                    "observe_reason": "o Cursor não avisa o Sentinel quando pede permissão",
                    "pending": [{
                        "tool": "Bash",
                        "subject": "ls",
                        "can_always": false,
                        "can_decide": false
                    }]
                },
                {
                    "id": "opencode:s1",
                    "name": "oc",
                    "cwd": "/p/o",
                    "last_event": "PermissionRequest",
                    "state": "pede_permissao",
                    "agent": "opencode",
                    "observe_only": false,
                    "pending": [{
                        "tool": "shell",
                        "subject": "touch per_1",
                        "can_always": false,
                        "can_decide": false
                    }]
                },
                {
                    "id": "s1",
                    "name": "claude",
                    "cwd": "/p/a",
                    "last_event": "PermissionRequest",
                    "pending": [{ "tool": "Bash", "subject": "npm test" }]
                }
            ]
        }"#;
        let resp: SessionsResponse = serde_json::from_str(json).unwrap();
        assert_eq!(
            format(&resp),
            concat!(
                "cursor-work\n",
                "  diretório: /p/c\n",
                "  último evento: UserPromptSubmit\n",
                "  pendentes: 1\n",
                "  - Bash: ls (só se responde no terminal: o Cursor não avisa o Sentinel quando pede permissão)\n",
                "oc\n",
                "  diretório: /p/o\n",
                "  último evento: PermissionRequest\n",
                "  pendentes: 1\n",
                "  - shell: touch per_1 (só se responde no terminal)\n",
                "claude\n",
                "  diretório: /p/a\n",
                "  último evento: PermissionRequest\n",
                "  pendentes: 1\n",
                "  - Bash: npm test\n",
            )
        );
    }

    #[test]
    fn status_is_unchanged_without_integration_notes() {
        let json = r#"{
            "sessions": [{
                "id": "s1",
                "name": "alpha",
                "cwd": "/home/user/demo",
                "last_event": "Stop",
                "pending": []
            }]
        }"#;
        let resp: SessionsResponse = serde_json::from_str(json).unwrap();
        let text = "alpha\n  diretório: /home/user/demo\n  último evento: Stop\n  pendentes: 0\n";
        assert_eq!(format(&resp), text);
        assert_eq!(format_with_integrations(&resp, &[]), text);
    }

    #[test]
    fn status_keeps_sessions_when_integrations_fails() {
        use std::io::{Read, Write};
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            for _ in 0..2 {
                let (mut sock, _) = listener.accept().unwrap();
                sock.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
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
                let request = String::from_utf8_lossy(&buf);
                let path = request
                    .lines()
                    .next()
                    .unwrap_or("")
                    .split_whitespace()
                    .nth(1)
                    .unwrap_or("");
                let (status, body) = if path == "/v1/sessions" {
                    (
                        "200 OK",
                        r#"{"sessions":[{"id":"s1","name":"alpha","cwd":"/p/a","last_event":"Stop","pending":[]}]}"#,
                    )
                } else {
                    ("404 Not Found", "")
                };
                let response = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = sock.write_all(response.as_bytes());
            }
        });
        let paths = temp_paths("integrations-fail");
        std::fs::create_dir_all(&paths.config_dir).unwrap();
        std::fs::write(paths.token_file(), "test-token").unwrap();
        let cfg = Config {
            port,
            timeout_secs: 1,
            session_ttl_mins: 60,
        };
        let mut out = Vec::new();
        let code = run_with(&paths, &cfg, &mut out, |_| Ok(Ownership::Mine));
        assert_eq!(code, 0);
        assert_eq!(
            String::from_utf8(out).unwrap(),
            "alpha\n  diretório: /p/a\n  último evento: Stop\n  pendentes: 0\n"
        );
        server.join().unwrap();
        let _ = std::fs::remove_dir_all(&paths.home);
    }

    #[test]
    fn status_escapes_cwd_event_tool_and_subject() {
        let resp: SessionsResponse = serde_json::from_value(serde_json::json!({
            "sessions": [{
                "id": "s1",
                "name": "alpha",
                "cwd": "/p/\u{202e}a\nb",
                "last_event": "Stop\nX",
                "pending": [{
                    "tool": "Bash\t",
                    "subject": "ls\u{202e}\nrm"
                }]
            }]
        }))
        .unwrap();
        let text = format(&resp);
        assert_eq!(
            text,
            concat!(
                "alpha\n",
                "  diretório: /p/\\u{202e}a\\nb\n",
                "  último evento: Stop\\nX\n",
                "  pendentes: 1\n",
                "  - Bash\\t: ls\\u{202e}\\nrm\n",
            )
        );
        for raw in ['\u{202e}', '\t'] {
            assert!(!text.contains(raw), "{text:?}");
        }
    }
}
