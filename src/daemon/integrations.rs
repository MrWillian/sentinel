//! Agents whose events the daemon did not recognize (design: daemon::integrations).

use crate::agent::Agent;
use crate::daemon::server::App;
use crate::protocol::IntegrationInfo;
use axum::extract::State as AxState;
use axum::Json;
use std::collections::BTreeMap;
use std::time::SystemTime;

/// Fixed name for an `agent` field the daemon does not know; the body text never reaches the list.
pub const UNKNOWN_AGENT: &str = "desconhecido";

/// The event names the daemon understands. Anything else is an unrecognized event.
pub fn is_recognized_event(event: &str) -> bool {
    matches!(
        event,
        "Stop" | "StopFailure" | "UserPromptSubmit" | "Notification" | "PermissionRequest"
    )
}

/// First instant of an unrecognized event per agent, kept only in memory.
#[derive(Debug, Default)]
pub struct Integrations {
    notes: BTreeMap<String, SystemTime>,
}

impl Integrations {
    /// Records `now` only when this agent has no warning yet. `None` is the fixed `desconhecido` name.
    pub fn note_unrecognized(&mut self, agent: Option<Agent>, now: SystemTime) {
        let name = agent
            .map(|agent| agent.wire().to_string())
            .unwrap_or_else(|| UNKNOWN_AGENT.to_string());
        self.notes.entry(name).or_insert(now);
    }

    /// A recognized event from the agent means its format is back: clear its warning.
    pub fn note_recognized(&mut self, agent: Agent) {
        self.notes.remove(agent.wire());
    }

    pub fn list(&self) -> Vec<IntegrationInfo> {
        self.notes
            .iter()
            .map(|(agent, since)| IntegrationInfo {
                agent: agent.clone(),
                since: rfc3339_utc(*since),
            })
            .collect()
    }
}

fn rfc3339_utc(t: SystemTime) -> String {
    let utc = time::OffsetDateTime::from(t).to_offset(time::UtcOffset::UTC);
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}Z",
        utc.year(),
        u8::from(utc.month()),
        utc.day(),
        utc.hour(),
        utc.minute(),
        utc.second(),
        utc.millisecond()
    )
}

/// `GET /v1/integrations`: one entry per agent with an unrecognized event.
pub(crate) async fn handle(AxState(app): AxState<App>) -> Json<Vec<IntegrationInfo>> {
    Json(app.ctx.integrations.lock().await.list())
}
