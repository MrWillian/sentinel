//! Cursor CLI: the payload of its hooks, translated.
//!
//! The session is only observed: nothing here is ever a wait or a permission
//! request (AGE-04).

use crate::protocol::EventBody;
use serde_json::Value;

/// What one hook payload means to the daemon.
#[derive(Debug, Clone)]
pub enum Translated {
    Event(Box<EventBody>),
    /// Known, and it changes nothing.
    Ignore,
    /// A shape this version of Sentinel does not read.
    Unrecognized,
}

/// `beforeSubmitPrompt` starts a turn and `stop`, whatever its `status`, ends it.
pub fn translate(payload: &Value) -> Translated {
    let (Some(id), Some(event)) = (
        filled(&payload["conversation_id"]),
        filled(&payload["hook_event_name"]),
    ) else {
        return Translated::Unrecognized;
    };
    let hook_event = match event {
        "beforeSubmitPrompt" => "UserPromptSubmit",
        "stop" => "Stop",
        _ => return Translated::Ignore,
    };
    Translated::Event(Box::new(EventBody {
        session_id: id.to_string(),
        // There is no `cwd` in the payload.
        cwd: payload["workspace_roots"][0]
            .as_str()
            .unwrap_or_default()
            .to_string(),
        hook_event: hook_event.to_string(),
        message: None,
        notification_type: None,
        last_assistant_message: None,
        transcript_path: None,
        claude_pid: None,
        claude_starttime: None,
        agent: Some("cursor".to_string()),
        agent_pid: None,
        agent_starttime: None,
        origin: None,
        generation_id: filled(&payload["generation_id"]).map(str::to_string),
    }))
}

fn filled(value: &Value) -> Option<&str> {
    value.as_str().filter(|text| !text.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    macro_rules! fixture {
        ($name:literal) => {
            serde_json::from_str::<Value>(include_str!(concat!(
                "../../tests/fixtures/agents/cursor/2026.12.10-bbb5732/",
                $name,
                ".json"
            )))
            .unwrap()
        };
    }

    fn event(payload: &Value) -> EventBody {
        match translate(payload) {
            Translated::Event(body) => *body,
            other => panic!("expected an event, got {other:?}"),
        }
    }

    macro_rules! version {
        ($version:literal) => {
            [
                include_str!(concat!(
                    "../../tests/fixtures/agents/cursor/",
                    $version,
                    "/sessionStart.json"
                )),
                include_str!(concat!(
                    "../../tests/fixtures/agents/cursor/",
                    $version,
                    "/beforeSubmitPrompt.json"
                )),
                include_str!(concat!(
                    "../../tests/fixtures/agents/cursor/",
                    $version,
                    "/stop.json"
                )),
            ]
            .map(|raw| serde_json::from_str::<Value>(raw).unwrap())
        };
    }

    /// Payloads of each tested `cursor-agent` version (AGENF-05).
    #[test]
    fn cursor_contract_payloads_translate_per_version() {
        for (version, [start, prompt, stop]) in [
            ("2026.12.10-bbb5732", version!("2026.12.10-bbb5732")),
            ("2026.12.23-045d656", version!("2026.12.23-045d656")),
        ] {
            for (payload, expected) in [(&prompt, "UserPromptSubmit"), (&stop, "Stop")] {
                assert_eq!(payload["cursor_version"], version);
                let body = event(payload);
                assert_eq!(body.hook_event, expected, "{version}");
                assert_eq!(body.session_id, payload["conversation_id"], "{version}");
                assert_eq!(body.cwd, "/tmp/p", "{version}");
                assert_eq!(
                    body.generation_id.as_deref(),
                    payload["generation_id"].as_str()
                );
                assert_eq!(body.agent.as_deref(), Some("cursor"));
                // The new versions name a transcript; no text is read from it.
                assert_eq!(body.transcript_path, None, "{version}");
                assert_eq!(body.last_assistant_message, None, "{version}");
            }
            assert!(matches!(translate(&start), Translated::Ignore), "{version}");
            for missing in ["conversation_id", "hook_event_name"] {
                let mut payload = stop.clone();
                payload.as_object_mut().unwrap().remove(missing);
                assert!(
                    matches!(translate(&payload), Translated::Unrecognized),
                    "{version} without {missing}"
                );
            }
        }
    }

    #[test]
    fn cursor_stop_is_stop_for_every_status() {
        for status in ["completed", "aborted", "error"] {
            let mut payload = fixture!("stop");
            payload["status"] = json!(status);
            assert_eq!(event(&payload).hook_event, "Stop", "{status}");
        }
    }

    #[test]
    fn cursor_never_yields_a_wait_or_a_permission() {
        for name in [
            "sessionStart",
            "sessionEnd",
            "beforeSubmitPrompt",
            "stop",
            "beforeShellExecution",
            "beforeMCPExecution",
            "preToolUse",
            "beforeReadFile",
            "subagentStart",
            "Notification",
            "PermissionRequest",
        ] {
            let mut payload = fixture!("stop");
            payload["hook_event_name"] = json!(name);
            match translate(&payload) {
                Translated::Event(body) => assert!(
                    matches!(body.hook_event.as_str(), "UserPromptSubmit" | "Stop"),
                    "{name} became {}",
                    body.hook_event
                ),
                Translated::Ignore => {}
                Translated::Unrecognized => panic!("{name}"),
            }
        }
    }
}
