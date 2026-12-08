//! Types shared by the hook, the daemon and `status` (design: protocol).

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
}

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
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PendingInfo {
    pub tool: String,
    pub subject: String,
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub can_always: bool,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub body: String,
}

/// One session as listed by `GET /v1/sessions`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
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
    pub status: String,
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
}
