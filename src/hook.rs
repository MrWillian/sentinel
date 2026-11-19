//! Bridge from Claude Code hooks to the daemon (design: hook).
//!
//! Never fails for Claude Code: any error means no stdout and exit code 0, so
//! Claude Code falls back to its own dialog (RF-08, RNF-01).

pub mod translate;

use crate::config::{Config, Paths};
use crate::protocol::{DecisionResponse, HookInput};
use crate::token;
use std::io::{Read, Write};
use std::time::Duration;

/// Budget for the daemon health check before a permission request.
const HEALTH_TIMEOUT: Duration = Duration::from_millis(200);
/// Total budget of `POST /v1/event`, so the hook ends within 100 ms (RNF-02).
const EVENT_TIMEOUT: Duration = Duration::from_millis(80);

/// Reads the hook JSON from `stdin`, talks to the daemon and writes the hook
/// output to `stdout`. Always returns 0.
pub fn run(stdin: impl Read, stdout: impl Write, paths: &Paths, cfg: &Config) -> i32 {
    let _ = forward(stdin, stdout, paths, cfg);
    0
}

fn forward(
    mut stdin: impl Read,
    mut stdout: impl Write,
    paths: &Paths,
    cfg: &Config,
) -> Option<()> {
    let mut raw = String::new();
    stdin.read_to_string(&mut raw).ok()?;
    let input: HookInput = serde_json::from_str(&raw).ok()?;
    let auth = format!("Bearer {}", token::read(paths).ok()?);
    let base = format!("http://127.0.0.1:{}", cfg.port);
    let claude_pid = Some(std::os::unix::process::parent_id());
    match input.hook_event_name.as_str() {
        "PermissionRequest" => {
            ureq::AgentBuilder::new()
                .timeout(HEALTH_TIMEOUT)
                .build()
                .get(&format!("{base}/v1/health"))
                .set("Authorization", &auth)
                .call()
                .ok()?;
            let body =
                serde_json::to_string(&translate::permission_body(&input, claude_pid)).ok()?;
            let resp = ureq::AgentBuilder::new()
                .timeout_connect(HEALTH_TIMEOUT)
                .timeout_read(Duration::from_secs(cfg.timeout_secs + 5))
                .build()
                .post(&format!("{base}/v1/permission"))
                .set("Authorization", &auth)
                .set("Content-Type", "application/json")
                .send_string(&body)
                .ok()?;
            let decision: DecisionResponse =
                serde_json::from_str(&resp.into_string().ok()?).ok()?;
            let out = translate::permission_output(&decision, &input)?;
            writeln!(stdout, "{out}").ok()?;
            stdout.flush().ok()
        }
        "Stop" | "Notification" => {
            let body = serde_json::to_string(&translate::event_body(&input, claude_pid)).ok()?;
            ureq::AgentBuilder::new()
                .timeout(EVENT_TIMEOUT)
                .build()
                .post(&format!("{base}/v1/event"))
                .set("Authorization", &auth)
                .set("Content-Type", "application/json")
                .send_string(&body)
                .ok()
                .map(|_| ())
        }
        _ => None,
    }
}
