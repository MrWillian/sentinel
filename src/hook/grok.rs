//! `sentinel hook --agent grok`: forwards the turn's start and end, and never
//! writes to stdout, so Grok never gets a decision from Sentinel (GRK-04,
//! GRK-09). The prompt and the transcript path stay here (GRKNF-01).

use crate::agent::Agent;
use crate::agents::grok::translate;
use crate::agents::Translated;
use crate::config::{Config, Paths};
use crate::portcheck::Ownership;
use crate::token;
use serde_json::Value;
use std::io::{self, Read};

pub(super) fn forward(
    mut stdin: impl Read,
    paths: &Paths,
    cfg: &Config,
    check: impl FnOnce(u16) -> io::Result<Ownership>,
) -> Option<()> {
    let mut raw = Vec::new();
    stdin.read_to_end(&mut raw).ok()?;
    // A payload that is not JSON has neither of the fields every event carries.
    let translated = serde_json::from_slice::<Value>(&raw)
        .map_or(Translated::Unrecognized, |payload| translate(&payload));
    let body = match translated {
        Translated::Event(body) => *body,
        Translated::Ignore => return Some(()),
        Translated::Unrecognized => super::unrecognized(Agent::Grok),
    };
    // The token only goes to a daemon of this user (AD-008).
    match check(cfg.port) {
        Ok(Ownership::Mine) => {}
        _ => return None,
    }
    let auth = format!("Bearer {}", token::read(paths).ok()?);
    super::post_event(cfg, &auth, &serde_json::to_string(&body).ok()?)
}
