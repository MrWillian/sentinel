//! Maps hook stdin to daemon bodies and daemon decisions to hook stdout.

use crate::protocol::{
    first_allow_rule, Decision, DecisionResponse, EventBody, HookInput, PermissionBody,
    SessionOrigin,
};
use serde_json::{json, Value};

/// Deny message when the daemon sends none (RF-14).
pub const DENY_MESSAGE: &str = "Negado pelo usuário na notificação";

pub fn permission_body(
    input: &HookInput,
    claude_pid: Option<u32>,
    claude_starttime: Option<u64>,
) -> PermissionBody {
    permission_body_with_origin(input, claude_pid, claude_starttime, None)
}

pub fn permission_body_with_origin(
    input: &HookInput,
    claude_pid: Option<u32>,
    claude_starttime: Option<u64>,
    origin: Option<SessionOrigin>,
) -> PermissionBody {
    PermissionBody {
        session_id: input.session_id.clone(),
        cwd: input.cwd.clone(),
        hook_event: input.hook_event_name.clone(),
        tool: input.tool_name.clone().unwrap_or_default(),
        input: input.tool_input.clone().unwrap_or(Value::Null),
        transcript_path: input.transcript_path.clone(),
        permission_suggestions: input.permission_suggestions.clone(),
        claude_pid,
        claude_starttime,
        agent: None,
        agent_pid: None,
        agent_starttime: None,
        origin,
    }
}

pub fn event_body(
    input: &HookInput,
    claude_pid: Option<u32>,
    claude_starttime: Option<u64>,
) -> EventBody {
    event_body_with_origin(input, claude_pid, claude_starttime, None)
}

pub fn event_body_with_origin(
    input: &HookInput,
    claude_pid: Option<u32>,
    claude_starttime: Option<u64>,
    origin: Option<SessionOrigin>,
) -> EventBody {
    EventBody {
        session_id: input.session_id.clone(),
        cwd: input.cwd.clone(),
        hook_event: input.hook_event_name.clone(),
        message: input.message.clone(),
        notification_type: input.notification_type.clone(),
        last_assistant_message: input.last_assistant_message.clone(),
        transcript_path: input.transcript_path.clone(),
        claude_pid,
        claude_starttime,
        agent: None,
        agent_pid: None,
        agent_starttime: None,
        origin,
        generation_id: None,
    }
}

/// `PermissionRequest` hook stdout for a daemon decision; `None` when there is
/// no decision, so Claude Code shows its own dialog. "Sempre permitir" (allow
/// with `remember`) carries only the first shown `addRules`/`allow` rule,
/// stored in `userSettings` (SEC-16).
pub fn permission_output(resp: &DecisionResponse, input: &HookInput) -> Option<Value> {
    let decision = match resp.decision? {
        Decision::Deny => json!({
            "behavior": "deny",
            "message": resp.reason.as_deref().unwrap_or(DENY_MESSAGE),
        }),
        Decision::Allow => {
            let mut d = json!({ "behavior": "allow" });
            let rules = user_settings_rules(&input.permission_suggestions);
            if resp.remember.is_some() && !rules.is_empty() {
                d["updatedPermissions"] = Value::Array(rules);
            }
            d
        }
    };
    Some(json!({
        "hookSpecificOutput": {
            "hookEventName": "PermissionRequest",
            "decision": decision,
        }
    }))
}

fn user_settings_rules(suggestions: &[Value]) -> Vec<Value> {
    match first_allow_rule(suggestions) {
        Some((rule, _)) => vec![json!({
            "type": "addRules",
            "rules": [rule],
            "behavior": "allow",
            "destination": "userSettings"
        })],
        None => vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PERMISSION: &str = include_str!("../../tests/fixtures/permission_request.json");
    const STOP: &str = include_str!("../../tests/fixtures/stop.json");

    fn request() -> HookInput {
        serde_json::from_str(PERMISSION).unwrap()
    }

    fn allow() -> DecisionResponse {
        DecisionResponse {
            decision: Some(Decision::Allow),
            ..Default::default()
        }
    }

    #[test]
    fn allow_maps_to_behavior_allow() {
        let out = permission_output(&allow(), &request()).unwrap();
        assert_eq!(
            out,
            json!({
                "hookSpecificOutput": {
                    "hookEventName": "PermissionRequest",
                    "decision": { "behavior": "allow" }
                }
            })
        );
    }

    #[test]
    fn deny_maps_to_behavior_deny_with_message() {
        let resp = DecisionResponse {
            decision: Some(Decision::Deny),
            reason: Some("Negado pelo usuário na notificação".into()),
            ..Default::default()
        };
        let expected = json!({
            "hookSpecificOutput": {
                "hookEventName": "PermissionRequest",
                "decision": {
                    "behavior": "deny",
                    "message": "Negado pelo usuário na notificação"
                }
            }
        });
        assert_eq!(permission_output(&resp, &request()).unwrap(), expected);

        // Without a reason from the daemon the same message is used.
        let bare = DecisionResponse {
            decision: Some(Decision::Deny),
            ..Default::default()
        };
        assert_eq!(permission_output(&bare, &request()).unwrap(), expected);
    }

    #[test]
    fn always_maps_suggestions_to_user_settings() {
        let mut input = request();
        input.permission_suggestions = vec![
            json!({
                "type": "addRules",
                "rules": [{ "toolName": "Bash", "ruleContent": "npm run test:*" }],
                "behavior": "allow",
                "destination": "localSettings"
            }),
            json!({ "type": "setMode", "mode": "acceptEdits", "destination": "session" }),
            json!({
                "type": "addRules",
                "rules": [{ "toolName": "Bash", "ruleContent": "rm:*" }],
                "behavior": "deny",
                "destination": "localSettings"
            }),
        ];
        let resp = DecisionResponse {
            remember: Some("Bash(npm run test:*)".into()),
            ..allow()
        };
        let out = permission_output(&resp, &input).unwrap();
        assert_eq!(
            out,
            json!({
                "hookSpecificOutput": {
                    "hookEventName": "PermissionRequest",
                    "decision": {
                        "behavior": "allow",
                        "updatedPermissions": [{
                            "type": "addRules",
                            "rules": [{ "toolName": "Bash", "ruleContent": "npm run test:*" }],
                            "behavior": "allow",
                            "destination": "userSettings"
                        }]
                    }
                }
            })
        );

        // Plain "Aprovar" (no remember) never adds rules, even with suggestions.
        let out = permission_output(&allow(), &input).unwrap();
        assert!(out["hookSpecificOutput"]["decision"]
            .get("updatedPermissions")
            .is_none());
    }

    #[test]
    fn null_decision_maps_to_no_output() {
        assert_eq!(
            permission_output(&DecisionResponse::default(), &request()),
            None
        );
    }

    #[test]
    fn permission_body_carries_hook_fields() {
        let b = permission_body(&request(), Some(42), Some(4242));
        assert_eq!(b.session_id, "abc123");
        assert_eq!(b.cwd, "/home/user/demo");
        assert_eq!(b.hook_event, "PermissionRequest");
        assert_eq!(b.tool, "Bash");
        assert_eq!(b.input["command"], "rm -rf node_modules");
        assert_eq!(
            b.transcript_path.as_deref(),
            Some("/home/user/.claude/projects/demo/00893aaf-19fa-41d2-8238-13269b9b3ca0.jsonl")
        );
        assert_eq!(b.permission_suggestions, request().permission_suggestions);
        assert_eq!(b.claude_pid, Some(42));
        assert_eq!(b.claude_starttime, Some(4242));
    }

    #[test]
    fn bodies_without_a_claude_carry_no_pid_or_starttime() {
        let p = permission_body(&request(), None, None);
        assert_eq!((p.claude_pid, p.claude_starttime), (None, None));
        let input: HookInput = serde_json::from_str(STOP).unwrap();
        let e = event_body(&input, None, None);
        assert_eq!((e.claude_pid, e.claude_starttime), (None, None));
    }

    #[test]
    fn event_body_carries_hook_fields() {
        let input: HookInput = serde_json::from_str(STOP).unwrap();
        let b = event_body(&input, Some(7), Some(77));
        assert_eq!(b.session_id, input.session_id);
        assert_eq!(b.cwd, input.cwd);
        assert_eq!(b.hook_event, "Stop");
        assert_eq!(
            b.last_assistant_message.as_deref(),
            Some("I've completed the refactoring. Here's a summary...")
        );
        assert_eq!(b.transcript_path, input.transcript_path);
        assert_eq!(b.message, None);
        assert_eq!(b.claude_pid, Some(7));
        assert_eq!(b.claude_starttime, Some(77));
    }

    #[test]
    fn bodies_carry_the_origin() {
        let origin = SessionOrigin {
            kind: "orca".into(),
            id: Some("repo::/p".into()),
            target: Some("1:2".into()),
        };
        let input: HookInput = serde_json::from_str(STOP).unwrap();
        let event = event_body_with_origin(&input, Some(7), Some(77), Some(origin.clone()));
        assert_eq!(event.origin, Some(origin.clone()));
        let event = event_body_with_origin(&input, Some(7), Some(77), None);
        assert_eq!(event.origin, None);

        let ask =
            permission_body_with_origin(&request(), Some(42), Some(4242), Some(origin.clone()));
        assert_eq!(ask.origin, Some(origin));
        let ask = permission_body_with_origin(&request(), Some(42), Some(4242), None);
        assert_eq!(ask.origin, None);
    }
}
