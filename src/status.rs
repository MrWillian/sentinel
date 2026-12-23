//! `sentinel status`: sessions and pending requests from the daemon (RF-18).

use crate::config::{Config, Paths};
use crate::portcheck::{self, Ownership};
use crate::protocol::{IntegrationInfo, SessionsResponse};
use crate::render::{truncate, LIMIT};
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
    let body = agent
        .get(&format!("http://127.0.0.1:{}/v1/integrations", cfg.port))
        .set("Authorization", &auth)
        .call()
        .ok()?
        .into_string()
        .ok()?;
    let integrations = serde_json::from_str(&body).ok()?;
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
            session.cwd,
            session.last_event,
            session.pending.len()
        ));
        for p in &session.pending {
            s.push_str(&format!(
                "  - {}: {}\n",
                p.tool,
                truncate(&p.subject, LIMIT)
            ));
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
}
