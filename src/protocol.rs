//! Types shared by the hook, the daemon and `status` (design: protocol).

use crate::agent::Agent;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Claude Code hook stdin. Unknown fields are ignored.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct HookInput {
    pub session_id: String,
    #[serde(default)]
    pub transcript_path: Option<String>,
    #[serde(default)]
    pub cwd: String,
    #[serde(default)]
    pub hook_event_name: String,
    #[serde(default)]
    pub tool_name: Option<String>,
    #[serde(default)]
    pub tool_input: Option<Value>,
    #[serde(default)]
    pub permission_suggestions: Vec<Value>,
    #[serde(default)]
    pub message: Option<String>,
    #[serde(default)]
    pub notification_type: Option<String>,
    #[serde(default)]
    pub last_assistant_message: Option<String>,
}

/// Where a session came from, kept by the daemon in memory (AD-048).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionOrigin {
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
}

impl SessionOrigin {
    pub fn validated(self) -> Option<SessionOrigin> {
        if self.kind != "orca" {
            return None;
        }
        if let Some(id) = &self.id {
            if id.len() > 512 || id.chars().any(|c| c.is_control()) {
                return None;
            }
        }
        if let Some(target) = &self.target {
            let allowed = target
                .chars()
                .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c) || c == '-' || c == ':');
            if target.len() > 128 || !allowed {
                return None;
            }
        }
        Some(self)
    }
}

/// Body of `POST /v1/permission`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PermissionBody {
    pub session_id: String,
    pub cwd: String,
    pub hook_event: String,
    pub tool: String,
    pub input: Value,
    #[serde(default)]
    pub transcript_path: Option<String>,
    #[serde(default)]
    pub permission_suggestions: Vec<Value>,
    #[serde(default)]
    pub claude_pid: Option<u32>,
    /// Field 22 of `/proc/<pid>/stat` at the hook; the daemon re-reads it (AD-028).
    #[serde(default)]
    pub claude_starttime: Option<u64>,
    /// Wire name of the agent; absent means `claude`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    /// The agent's process, for any agent; wins over `claude_pid`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_pid: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_starttime: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<SessionOrigin>,
}

/// Body of `POST /v1/event`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventBody {
    pub session_id: String,
    pub cwd: String,
    pub hook_event: String,
    #[serde(default)]
    pub message: Option<String>,
    #[serde(default)]
    pub notification_type: Option<String>,
    #[serde(default)]
    pub last_assistant_message: Option<String>,
    #[serde(default)]
    pub transcript_path: Option<String>,
    #[serde(default)]
    pub claude_pid: Option<u32>,
    /// Field 22 of `/proc/<pid>/stat` at the hook; the daemon re-reads it (AD-028).
    #[serde(default)]
    pub claude_starttime: Option<u64>,
    /// Wire name of the agent; absent means `claude`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    /// The agent's process, for any agent; wins over `claude_pid`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_pid: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_starttime: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<SessionOrigin>,
    /// Cursor's id for one turn. It sends two `stop` for an aborted or failed
    /// one, and this tells they are the same end.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generation_id: Option<String>,
}

macro_rules! agent_accessors {
    ($body:ty) => {
        impl $body {
            /// The agent of the body; `None` for a name the daemon does not know.
            pub fn agent(&self) -> Option<Agent> {
                match self.agent.as_deref() {
                    None => Some(Agent::Claude),
                    Some(name) => Agent::from_wire(name),
                }
            }

            /// Pid and start time of the agent's process. The two come from the
            /// same pair of fields: `agent_*` when `agent_pid` is there.
            pub fn process(&self) -> (Option<u32>, Option<u64>) {
                match self.agent_pid {
                    Some(pid) => (Some(pid), self.agent_starttime),
                    None => (self.claude_pid, self.claude_starttime),
                }
            }
        }
    };
}

agent_accessors!(PermissionBody);
agent_accessors!(EventBody);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Decision {
    Allow,
    Deny,
}

/// Response of `POST /v1/permission`; `decision: null` means "no decision".
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DecisionResponse {
    pub decision: Option<Decision>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remember: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_permissions: Option<Vec<Value>>,
}

/// One pending permission request as listed by `GET /v1/sessions`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PendingInfo {
    pub tool: String,
    pub subject: String,
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub can_always: bool,
    /// The rule "Sempre permitir" would store, as the widget shows it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub always_rule: Option<String>,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub body: String,
    /// Whether a decision here reaches the agent.
    #[serde(default = "yes")]
    pub can_decide: bool,
    /// Whether the request may offer Aprovar/Sempre permitir (AD-072).
    #[serde(default = "yes")]
    pub can_approve: bool,
}

impl Default for PendingInfo {
    fn default() -> PendingInfo {
        PendingInfo {
            tool: String::new(),
            subject: String::new(),
            id: String::new(),
            created_at: String::new(),
            can_always: false,
            always_rule: None,
            title: String::new(),
            body: String::new(),
            can_decide: true,
            can_approve: true,
        }
    }
}

fn yes() -> bool {
    true
}

fn claude() -> String {
    Agent::Claude.wire().to_string()
}

/// One session as listed by `GET /v1/sessions`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionInfo {
    pub id: String,
    pub name: String,
    pub cwd: String,
    pub last_event: String,
    pub pending: Vec<PendingInfo>,
    #[serde(default)]
    pub state: String,
    #[serde(default)]
    pub state_since: String,
    #[serde(default)]
    pub snippet: Option<String>,
    /// Wire name of the agent.
    #[serde(default = "claude")]
    pub agent: String,
    /// The agent takes no decision from outside its terminal.
    #[serde(default)]
    pub observe_only: bool,
    #[serde(default)]
    pub observe_reason: Option<String>,
    /// Display name of the session's Orca workspace.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace: Option<String>,
}

impl Default for SessionInfo {
    fn default() -> SessionInfo {
        SessionInfo {
            id: String::new(),
            name: String::new(),
            cwd: String::new(),
            last_event: String::new(),
            pending: Vec::new(),
            state: String::new(),
            state_since: String::new(),
            snippet: None,
            agent: claude(),
            observe_only: false,
            observe_reason: None,
            workspace: None,
        }
    }
}

/// An agent whose events the daemon did not recognize, as listed by
/// `GET /v1/integrations`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct IntegrationInfo {
    pub agent: String,
    /// RFC 3339, the first unrecognized event.
    pub since: String,
}

/// SSE payload for one permission request (PRD example plus rendered text).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RequestEvent {
    pub id: String,
    pub session_id: String,
    pub tool: String,
    pub subject: String,
    pub title: String,
    pub body: String,
    pub created_at: String,
    pub can_always: bool,
    /// The rule "Sempre permitir" would store, as the widget shows it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub always_rule: Option<String>,
    pub status: String,
    /// Same as [`PendingInfo::can_decide`]; on the wire only when `false`.
    #[serde(default = "yes", skip_serializing_if = "Clone::clone")]
    pub can_decide: bool,
    /// Same as [`PendingInfo::can_approve`]; on the wire only when `false`.
    #[serde(default = "yes", skip_serializing_if = "Clone::clone")]
    pub can_approve: bool,
}

/// One server-sent event. The event name is the variant; `data` is the payload.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum StreamEvent {
    Snapshot(SessionsResponse),
    Session(SessionInfo),
    SessionGone { id: String },
    Request(RequestEvent),
}

/// Response of `GET /v1/sessions`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SessionsResponse {
    pub sessions: Vec<SessionInfo>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Urgency {
    Low,
    Normal,
    Critical,
}

/// First rule of the first `addRules`/`allow` suggestion: the rule JSON and
/// its display text `Tool(content)` or `Tool` (SEC-15, SEC-16).
pub fn first_allow_rule(suggestions: &[Value]) -> Option<(Value, String)> {
    let suggestion = suggestions
        .iter()
        .find(|s| s["type"] == "addRules" && s["behavior"] == "allow")?;
    let rule = suggestion["rules"].as_array()?.first()?.clone();
    let tool = rule["toolName"].as_str()?;
    let text = match rule["ruleContent"].as_str() {
        Some(content) => format!("{tool}({content})"),
        None => tool.to_string(),
    };
    Some((rule, text))
}

/// What the notifier shows; built by `render`.
#[derive(Debug, Clone, PartialEq)]
pub struct NotificationSpec {
    pub title: String,
    pub body: String,
    /// `(key, label)` pairs, in display order.
    pub actions: Vec<(String, String)>,
    pub urgency: Urgency,
    pub replaces_id: Option<u32>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// `generation_id` is the Cursor's: without it, a body is byte for byte
    /// what it was before the field (AGE-17).
    #[test]
    fn a_claude_event_serializes_as_before_generation_id() {
        let before = concat!(
            r#"{"session_id":"s","cwd":"/p","hook_event":"Stop","message":null,"#,
            r#""notification_type":null,"last_assistant_message":"fim","#,
            r#""transcript_path":null,"claude_pid":7,"claude_starttime":70}"#
        );
        let input: HookInput = serde_json::from_value(json!({
            "session_id": "s", "cwd": "/p", "hook_event_name": "Stop",
            "last_assistant_message": "fim",
        }))
        .unwrap();
        let body = crate::hook::translate::event_body_with_origin(&input, Some(7), Some(70), None);
        assert_eq!(serde_json::to_string(&body).unwrap(), before);
        let read: EventBody = serde_json::from_str(before).unwrap();
        assert_eq!(read.generation_id, None);
        assert_eq!(serde_json::to_string(&read).unwrap(), before);
    }

    #[test]
    fn body_without_agent_is_claude() {
        let old = r#"{"session_id":"s","cwd":"/p","hook_event":"Stop","claude_pid":7,"claude_starttime":70}"#;
        let body: EventBody = serde_json::from_str(old).unwrap();
        assert_eq!(body.agent(), Some(Agent::Claude));
        assert_eq!(body.process(), (Some(7), Some(70)));
        // And the hook's body does not grow.
        assert!(!serde_json::to_string(&body).unwrap().contains("agent"));

        let ask = r#"{"session_id":"s","cwd":"/p","hook_event":"PermissionRequest","tool":"Bash","input":{}}"#;
        let ask: PermissionBody = serde_json::from_str(ask).unwrap();
        assert_eq!(ask.agent(), Some(Agent::Claude));

        let other: EventBody = serde_json::from_str(
            r#"{"session_id":"s","cwd":"/p","hook_event":"Stop","agent":"outro-agente"}"#,
        )
        .unwrap();
        assert_eq!(other.agent(), None);
    }

    #[test]
    fn agent_pid_wins_over_claude_pid() {
        let both = r#"{"session_id":"s","cwd":"/p","hook_event":"Stop","agent":"opencode",
            "claude_pid":7,"claude_starttime":70,"agent_pid":8,"agent_starttime":80}"#;
        let body: EventBody = serde_json::from_str(both).unwrap();
        assert_eq!(body.agent(), Some(Agent::Opencode));
        assert_eq!(body.process(), (Some(8), Some(80)));
        // A start time of one process is never paired with the pid of another.
        let lone = r#"{"session_id":"s","cwd":"/p","hook_event":"Stop",
            "claude_starttime":70,"agent_pid":8}"#;
        let body: EventBody = serde_json::from_str(lone).unwrap();
        assert_eq!(body.process(), (Some(8), None));
    }

    #[test]
    fn old_sessions_json_still_parses() {
        let old = r#"{"sessions":[{"id":"s","name":"n","cwd":"/p","last_event":"Stop",
            "pending":[{"tool":"Bash","subject":"ls","id":"r-1"}]}]}"#;
        let parsed: SessionsResponse = serde_json::from_str(old).unwrap();
        let session = &parsed.sessions[0];
        assert_eq!(session.agent, "claude");
        assert!(!session.observe_only);
        assert_eq!(session.observe_reason, None);
        assert!(session.pending[0].can_decide);

        let observed = SessionInfo {
            agent: "cursor".into(),
            observe_only: true,
            observe_reason: Some("motivo".into()),
            ..SessionInfo::default()
        };
        let value = serde_json::to_value(&observed).unwrap();
        assert_eq!(value["agent"], "cursor");
        assert_eq!(value["observe_only"], true);
        assert_eq!(value["observe_reason"], "motivo");
    }

    const PERMISSION: &str = include_str!("../tests/fixtures/permission_request.json");
    const STOP: &str = include_str!("../tests/fixtures/stop.json");
    const NOTIFICATION: &str = include_str!("../tests/fixtures/notification.json");

    #[test]
    fn hook_input_parses_documented_fixtures() {
        let p: HookInput = serde_json::from_str(PERMISSION).unwrap();
        assert_eq!(p.session_id, "abc123");
        assert_eq!(p.cwd, "/home/user/demo");
        assert_eq!(p.hook_event_name, "PermissionRequest");
        assert_eq!(p.tool_name.as_deref(), Some("Bash"));
        assert_eq!(
            p.tool_input.as_ref().unwrap()["command"],
            "rm -rf node_modules"
        );
        assert_eq!(p.permission_suggestions.len(), 1);
        assert_eq!(p.permission_suggestions[0]["type"], "addRules");

        let n: HookInput = serde_json::from_str(NOTIFICATION).unwrap();
        assert_eq!(n.hook_event_name, "Notification");
        assert_eq!(
            n.message.as_deref(),
            Some("Claude needs your permission to use Bash")
        );
        assert_eq!(n.notification_type.as_deref(), Some("permission_prompt"));

        // Unknown fields (stop_hook_active, background_tasks, session_crons) are ignored.
        let s: HookInput = serde_json::from_str(STOP).unwrap();
        assert_eq!(s.hook_event_name, "Stop");
        assert_eq!(
            s.last_assistant_message.as_deref(),
            Some("I've completed the refactoring. Here's a summary...")
        );
        assert!(s.tool_name.is_none());
    }

    #[test]
    fn decision_response_serializes_null_without_decision() {
        let json = serde_json::to_string(&DecisionResponse::default()).unwrap();
        assert_eq!(json, r#"{"decision":null}"#);
    }

    #[test]
    fn first_allow_rule_takes_first_rule_of_first_allow_suggestion() {
        let suggestions = vec![
            json!({ "type": "setMode", "mode": "acceptEdits" }),
            json!({
                "type": "addRules",
                "rules": [{ "toolName": "Bash", "ruleContent": "rm:*" }],
                "behavior": "deny"
            }),
            json!({
                "type": "addRules",
                "rules": [
                    { "toolName": "Bash", "ruleContent": "npm run test:*" },
                    { "toolName": "Bash", "ruleContent": "npm run lint" }
                ],
                "behavior": "allow",
                "destination": "localSettings"
            }),
            json!({
                "type": "addRules",
                "rules": [{ "toolName": "WebSearch" }],
                "behavior": "allow"
            }),
        ];
        let (rule, text) = first_allow_rule(&suggestions).unwrap();
        assert_eq!(
            rule,
            json!({ "toolName": "Bash", "ruleContent": "npm run test:*" })
        );
        assert_eq!(text, "Bash(npm run test:*)");

        let no_allow = vec![
            json!({ "type": "setMode", "mode": "acceptEdits" }),
            json!({
                "type": "addRules",
                "rules": [{ "toolName": "Bash", "ruleContent": "rm:*" }],
                "behavior": "deny"
            }),
        ];
        assert_eq!(first_allow_rule(&no_allow), None);
        assert_eq!(first_allow_rule(&[]), None);
    }

    #[test]
    fn decision_response_serializes_allow_lowercase() {
        let r = DecisionResponse {
            decision: Some(Decision::Allow),
            remember: Some("Bash(npm run test:*)".into()),
            ..Default::default()
        };
        let v: Value = serde_json::to_value(&r).unwrap();
        assert_eq!(v["decision"], "allow");
        assert_eq!(v["remember"], "Bash(npm run test:*)");
        assert!(v.get("reason").is_none());
    }

    /// Old `/v1/sessions` JSON has no request id or session phase. The new JSON does.
    #[test]
    fn sessions_json_accepts_the_old_body_and_the_new_one() {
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

        assert_eq!(old.sessions[0].pending[0].id, "");
        assert!(!old.sessions[0].pending[0].can_always);
        assert_eq!(old.sessions[0].state, "");
        assert_eq!(old.sessions[0].snippet, None);

        assert_eq!(new.sessions[0].state, "terminou");
        assert_eq!(new.sessions[0].state_since, "2026-11-28T12:00:00Z");
        assert_eq!(new.sessions[0].snippet.as_deref(), Some("fim"));
        let pending = &new.sessions[0].pending[0];
        assert_eq!(pending.id, "r-41");
        assert_eq!(pending.created_at, "2026-11-28T12:00:01Z");
        assert!(pending.can_always);
        assert_eq!(pending.title, "Permissão");
        assert_eq!(pending.body, "npm test");

        assert_eq!(old.sessions[0].id, new.sessions[0].id);
        assert_eq!(old.sessions[0].name, new.sessions[0].name);
        assert_eq!(old.sessions[0].cwd, new.sessions[0].cwd);
        assert_eq!(old.sessions[0].last_event, new.sessions[0].last_event);
        assert_eq!(old.sessions[0].pending[0].tool, pending.tool);
        assert_eq!(old.sessions[0].pending[0].subject, pending.subject);
    }

    #[test]
    fn sessions_json_without_workspace_still_parses() {
        let old = r#"{"sessions":[{"id":"s","name":"n","cwd":"/p","last_event":"Stop",
            "pending":[],"state":"terminou","state_since":"2026-12-24T12:00:00Z",
            "snippet":null,"agent":"claude","observe_only":false,"observe_reason":null}]}"#;
        let parsed: SessionsResponse = serde_json::from_str(old).unwrap();
        assert_eq!(parsed.sessions[0].workspace, None);
        assert_eq!(parsed.sessions[0].state, "terminou");
    }

    #[test]
    fn sessions_json_adds_only_the_workspace_field() {
        let before = [
            "agent",
            "cwd",
            "id",
            "last_event",
            "name",
            "observe_only",
            "observe_reason",
            "pending",
            "snippet",
            "state",
            "state_since",
        ];
        let keys = |session: &SessionInfo| -> Vec<String> {
            let value = serde_json::to_value(session).unwrap();
            let mut keys: Vec<String> = value.as_object().unwrap().keys().cloned().collect();
            keys.sort();
            keys
        };

        assert_eq!(keys(&SessionInfo::default()), before);

        let named = SessionInfo {
            workspace: Some("danio".into()),
            ..SessionInfo::default()
        };
        let mut expected = before.to_vec();
        expected.push("workspace");
        assert_eq!(keys(&named), expected);
        assert_eq!(serde_json::to_value(&named).unwrap()["workspace"], "danio");
    }

    #[test]
    fn origin_validation_accepts_a_bounded_orca_origin() {
        let origin = SessionOrigin {
            kind: "orca".into(),
            id: Some("repo::/p/alpha".into()),
            target: Some("ab-1:2f".into()),
        };
        assert_eq!(origin.clone().validated(), Some(origin));

        let max = SessionOrigin {
            kind: "orca".into(),
            id: Some("a".repeat(512)),
            target: Some("a".repeat(128)),
        };
        assert_eq!(max.clone().validated(), Some(max));

        let bare = SessionOrigin {
            kind: "orca".into(),
            id: None,
            target: None,
        };
        assert_eq!(bare.clone().validated(), Some(bare));
    }

    #[test]
    fn origin_validation_rejects_unknown_kind_long_id_control_chars_and_bad_target() {
        let base = SessionOrigin {
            kind: "orca".into(),
            id: Some("repo::/p".into()),
            target: Some("1:2".into()),
        };
        let invalid = [
            SessionOrigin {
                kind: "vscode".into(),
                ..base.clone()
            },
            SessionOrigin {
                id: Some("a".repeat(513)),
                ..base.clone()
            },
            SessionOrigin {
                id: Some("a\nb".into()),
                ..base.clone()
            },
            SessionOrigin {
                id: Some("a\u{0}b".into()),
                ..base.clone()
            },
            SessionOrigin {
                target: Some("a".repeat(129)),
                ..base.clone()
            },
            SessionOrigin {
                target: Some("TAB:1".into()),
                ..base.clone()
            },
            SessionOrigin {
                target: Some("tab_1:leaf".into()),
                ..base.clone()
            },
            SessionOrigin {
                target: Some("g".into()),
                ..base.clone()
            },
            SessionOrigin {
                target: Some("1:2\n".into()),
                ..base.clone()
            },
        ];
        for origin in invalid {
            assert_eq!(origin.clone().validated(), None, "{origin:?}");
        }
    }

    #[test]
    fn bodies_without_origin_still_parse() {
        let old_event = r#"{"session_id":"s","cwd":"/p","hook_event":"Stop","claude_pid":7}"#;
        let event: EventBody = serde_json::from_str(old_event).unwrap();
        assert_eq!(event.origin, None);
        assert!(!serde_json::to_string(&event).unwrap().contains("origin"));

        let old_permission = r#"{"session_id":"s","cwd":"/p","hook_event":"PermissionRequest",
            "tool":"Bash","input":{}}"#;
        let permission: PermissionBody = serde_json::from_str(old_permission).unwrap();
        assert_eq!(permission.origin, None);
        assert!(!serde_json::to_string(&permission)
            .unwrap()
            .contains("origin"));

        let with_origin = r#"{"session_id":"s","cwd":"/p","hook_event":"Stop",
            "origin":{"kind":"orca","id":"repo::/p"}}"#;
        let event: EventBody = serde_json::from_str(with_origin).unwrap();
        assert_eq!(
            event.origin,
            Some(SessionOrigin {
                kind: "orca".into(),
                id: Some("repo::/p".into()),
                target: None,
            })
        );
    }
}
