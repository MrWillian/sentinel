//! `sentinel status`: sessions and pending requests from the daemon (RF-18).

use crate::config::{Config, Paths};
use crate::protocol::SessionsResponse;
use crate::render::{truncate, LIMIT};
use crate::token;
use std::io::Write;
use std::time::Duration;

/// Prints the daemon's sessions to `out`; "daemon parado" and 1 when it cannot be reached.
pub fn run(paths: &Paths, cfg: &Config, mut out: impl Write) -> i32 {
    let Some(resp) = fetch(paths, cfg) else {
        let _ = writeln!(out, "daemon parado");
        return 1;
    };
    let _ = write!(out, "{}", format(&resp));
    0
}

fn fetch(paths: &Paths, cfg: &Config) -> Option<SessionsResponse> {
    let token = token::read(paths).ok()?;
    let body = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(2))
        .build()
        .get(&format!("http://127.0.0.1:{}/v1/sessions", cfg.port))
        .set("Authorization", &format!("Bearer {token}"))
        .call()
        .ok()?
        .into_string()
        .ok()?;
    serde_json::from_str(&body).ok()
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
