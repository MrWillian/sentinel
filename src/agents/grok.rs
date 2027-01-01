//! Grok Build: the payload of its native hooks, translated (spike.md, 2.0.31).
//!
//! The session is only observed: nothing here is ever a wait or a permission
//! request (GRK-04). The prompt and the transcript path never leave this file,
//! so the daemon reads nothing of Grok's session (GRKNF-01).

use super::{filled, Translated};
use crate::protocol::EventBody;
use serde_json::Value;

/// `user_prompt_submit` starts a turn; `stop` with `reason` `end_turn`,
/// `stop_failure` and `stop_cancelled` end it. The names read are the camelCase
/// ones.
pub fn translate(payload: &Value) -> Translated {
    let (Some(id), Some(event)) = (
        filled(&payload["sessionId"]),
        filled(&payload["hookEventName"]),
    ) else {
        return Translated::Unrecognized;
    };
    // A subagent has its own session, which never ends a turn (spike.md).
    if !payload["subagentType"].is_null() {
        return Translated::Ignore;
    }
    let hook_event = match event {
        "user_prompt_submit" => "UserPromptSubmit",
        "stop" => match payload["reason"].as_str() {
            Some("end_turn") => "Stop",
            // The `Stop` of the end of the session (`shutdown`), and any other.
            Some(_) => return Translated::Ignore,
            None => return Translated::Unrecognized,
        },
        "stop_failure" | "stop_cancelled" => "Stop",
        _ => return Translated::Ignore,
    };
    Translated::Event(Box::new(EventBody {
        session_id: id.to_string(),
        cwd: filled(&payload["cwd"])
            .or_else(|| filled(&payload["workspaceRoot"]))
            .unwrap_or_default()
            .to_string(),
        hook_event: hook_event.to_string(),
        message: None,
        notification_type: None,
        last_assistant_message: filled(&payload["lastAssistantMessage"]).map(str::to_string),
        transcript_path: None,
        claude_pid: None,
        claude_starttime: None,
        agent: Some("grok".to_string()),
        agent_pid: None,
        agent_starttime: None,
        origin: None,
        // The id of the turn, which every report of that turn carries.
        generation_id: filled(&payload["promptId"]).map(str::to_string),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    macro_rules! fixture {
        ($name:literal) => {
            serde_json::from_str::<Value>(include_str!(concat!(
                "../../tests/fixtures/agents/grok/2.0.31/",
                $name,
                ".json"
            )))
            .unwrap()
        };
    }

    fn event(payload: &Value) -> EventBody {
        match translate(payload) {
            Translated::Event(body) => *body,
            other => panic!("expected an event, got {other:?} for {payload}"),
        }
    }

    fn ignored(payload: &Value) -> bool {
        matches!(translate(payload), Translated::Ignore)
    }

    fn unrecognized(payload: &Value) -> bool {
        matches!(translate(payload), Translated::Unrecognized)
    }

    fn without(mut payload: Value, keys: &[&str]) -> Value {
        for key in keys {
            payload.as_object_mut().unwrap().remove(*key);
        }
        payload
    }

    /// Payloads of each tested Grok version (GRKNF-05).
    #[test]
    fn grok_contract_payloads_translate_2_0_31() {
        for (payload, expected) in [
            (fixture!("UserPromptSubmit"), "UserPromptSubmit"),
            (fixture!("Stop"), "Stop"),
            (fixture!("StopFailure"), "Stop"),
            (fixture!("StopCancelled"), "Stop"),
        ] {
            let body = event(&payload);
            assert_eq!(body.hook_event, expected);
            assert_eq!(body.session_id, payload["sessionId"]);
            assert_eq!(body.cwd, "/tmp/p");
            assert_eq!(body.agent.as_deref(), Some("grok"));
            assert_eq!(body.generation_id.as_deref(), payload["promptId"].as_str());
            assert!(body.generation_id.is_some(), "{expected}");
            assert_eq!(
                body.last_assistant_message.as_deref(),
                payload["lastAssistantMessage"].as_str()
            );
            assert_eq!(body.transcript_path, None, "{expected}");
            assert_eq!(body.message, None, "{expected}");
            assert_eq!(body.notification_type, None, "{expected}");
        }
    }

    #[test]
    fn grok_prompt_starts_the_turn() {
        let prompt = fixture!("UserPromptSubmit");
        let body = event(&prompt);
        assert_eq!(body.hook_event, "UserPromptSubmit");
        assert_eq!(body.cwd, prompt["cwd"]);

        // Without `cwd`, the workspace root.
        let mut rooted = without(prompt, &["cwd"]);
        rooted["workspaceRoot"] = json!("/tmp/root");
        assert_eq!(event(&rooted).cwd, "/tmp/root");
        assert_eq!(event(&without(rooted, &["workspaceRoot"])).cwd, "");
    }

    #[test]
    fn grok_three_ends_are_stop() {
        for payload in [
            fixture!("Stop"),
            fixture!("StopFailure"),
            fixture!("StopCancelled"),
        ] {
            assert_eq!(event(&payload).hook_event, "Stop", "{payload}");
        }
    }

    #[test]
    fn grok_session_end_stop_is_ignored() {
        let shutdown = fixture!("StopShutdown");
        assert_eq!(shutdown["reason"], "shutdown");
        assert!(ignored(&shutdown));
        let mut other = fixture!("Stop");
        other["reason"] = json!("something_else");
        assert!(ignored(&other));
    }

    #[test]
    fn grok_subagent_events_are_ignored() {
        for payload in [
            fixture!("SubagentStart"),
            fixture!("SubagentUserPromptSubmit"),
            fixture!("SubagentStop"),
            fixture!("SubagentSessionEnd"),
        ] {
            assert!(payload["subagentType"].is_string(), "{payload}");
            assert!(ignored(&payload), "{payload}");
        }
        // The same field silences an end of turn too.
        let mut stop = fixture!("Stop");
        stop["subagentType"] = json!("general-purpose");
        assert!(ignored(&stop));
    }

    #[test]
    fn grok_other_events_are_ignored() {
        assert!(ignored(&fixture!("Notification")));
        for name in ["session_start", "session_end", "pre_tool_use", "other"] {
            let mut payload = fixture!("Stop");
            payload["hookEventName"] = json!(name);
            assert!(ignored(&payload), "{name}");
        }
    }

    #[test]
    fn grok_unknown_shape_is_unrecognized() {
        let stop = fixture!("Stop");
        assert!(unrecognized(&without(stop.clone(), &["sessionId"])));
        assert!(unrecognized(&without(stop.clone(), &["hookEventName"])));
        assert!(unrecognized(&without(stop, &["reason"])));
        // The Cursor entry that Grok imports is not its native envelope.
        assert!(unrecognized(&fixture!("CursorEntryStop")));
        assert!(unrecognized(&json!([])));
    }

    #[test]
    fn grok_end_without_text_or_prompt_id_has_neither() {
        let cancelled = fixture!("StopCancelled");
        assert!(cancelled.get("lastAssistantMessage").is_none());
        assert_eq!(event(&cancelled).last_assistant_message, None);
        let body = event(&without(cancelled, &["promptId"]));
        assert_eq!(body.generation_id, None);
    }
}
