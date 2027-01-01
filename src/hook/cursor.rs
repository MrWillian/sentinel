//! `sentinel hook --agent cursor`: forwards the turn's start and end, and never
//! writes to stdout, so Cursor never gets a decision from Sentinel (AGE-04).

use crate::agent::Agent;
use crate::agents::cursor::translate;
use crate::agents::Translated;
use crate::config::{Config, Paths};
use crate::portcheck::Ownership;
use crate::procinfo::ProcRoot;
use crate::protocol::EventBody;
use crate::token;
use serde_json::Value;
use std::io::{self, Read};

/// Sent for a payload this version does not read. The daemon knows no such
/// event, so it warns about the agent and creates no session (AGE-13). Nothing
/// of the payload goes with it.
const UNRECOGNIZED: &str = "unrecognized";

pub(super) fn forward(
    mut stdin: impl Read,
    paths: &Paths,
    cfg: &Config,
    check: impl FnOnce(u16) -> io::Result<Ownership>,
    proc_root: ProcRoot,
    self_pid: u32,
) -> Option<()> {
    let mut raw = Vec::new();
    stdin.read_to_end(&mut raw).ok()?;
    let translated = serde_json::from_slice::<Value>(&raw)
        .map_or(Translated::Unrecognized, |payload| translate(&payload));
    let mut body = match translated {
        Translated::Event(body) => *body,
        Translated::Ignore => return Some(()),
        Translated::Unrecognized => unrecognized(),
    };
    // The token only goes to a daemon of this user (AD-008).
    match check(cfg.port) {
        Ok(Ownership::Mine) => {}
        _ => return None,
    }
    let auth = format!("Bearer {}", token::read(paths).ok()?);
    let cursor = proc_root.find_agent(self_pid, Agent::Cursor);
    body.agent_pid = cursor.map(|id| id.pid);
    body.agent_starttime = cursor.map(|id| id.starttime);
    body.origin = cursor.and_then(|id| super::origin_from_chain(&proc_root, id));
    super::post_event(cfg, &auth, &serde_json::to_string(&body).ok()?)
}

fn unrecognized() -> EventBody {
    EventBody {
        session_id: String::new(),
        cwd: String::new(),
        hook_event: UNRECOGNIZED.to_string(),
        message: None,
        notification_type: None,
        last_assistant_message: None,
        transcript_path: None,
        claude_pid: None,
        claude_starttime: None,
        agent: Some(Agent::Cursor.wire().to_string()),
        agent_pid: None,
        agent_starttime: None,
        origin: None,
        generation_id: None,
    }
}
