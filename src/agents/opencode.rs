//! opencode v2: the envelope of the `sentinel.js` plugin, translated.
//!
//! The envelope is `{ event, directory, agent_pid, agent_starttime, text }`,
//! with the server's event untouched in `event`.

use crate::agent::Agent;
use crate::protocol::{EventBody, PermissionBody};
use serde_json::{json, Value};

/// What one event of the server means to the daemon.
#[derive(Debug, Clone)]
pub enum Translated {
    Event(Box<EventBody>),
    Permission(Box<PermissionBody>),
    /// The request with this id was answered somewhere.
    Replied(String),
    /// The plugin could not deliver a decision; `pending` while opencode still asks.
    ReplyFailed {
        request: Box<PermissionBody>,
        id: String,
        error: String,
        pending: bool,
    },
    /// Known, and it changes nothing.
    Ignore,
    /// A shape this version of Sentinel does not read; holds the event type.
    Unrecognized(String),
}

pub fn translate(envelope: &Value) -> Translated {
    let event = &envelope["event"];
    let Some(kind) = event["type"].as_str() else {
        return Translated::Unrecognized(String::new());
    };
    let data = &event["data"];
    let read = match kind {
        "session.execution.started" => data["sessionID"]
            .as_str()
            .map(|id| state(envelope, id, "UserPromptSubmit")),
        "session.execution.succeeded"
        | "session.execution.interrupted"
        | "session.execution.failed" => data["sessionID"].as_str().map(|id| {
            let mut body = state(envelope, id, "Stop");
            body.last_assistant_message = text(&envelope["text"]);
            body
        }),
        "form.created" => data["form"]["sessionID"].as_str().map(|id| {
            let form = &data["form"];
            let mut body = state(envelope, id, "Notification");
            body.notification_type = Some("elicitation_dialog".to_string());
            body.message = text(&form["fields"][0]["description"]).or_else(|| text(&form["title"]));
            body
        }),
        "permission.asked" => {
            return permission(envelope).map_or_else(
                || Translated::Unrecognized(kind.to_string()),
                |body| Translated::Permission(Box::new(body)),
            )
        }
        "sentinel.reply_failed" => {
            return match (permission(envelope), data["id"].as_str()) {
                (Some(request), Some(id)) => Translated::ReplyFailed {
                    request: Box::new(request),
                    id: id.to_string(),
                    error: data["error"].as_str().unwrap_or_default().to_string(),
                    pending: data["pending"].as_bool().unwrap_or(false),
                },
                _ => Translated::Unrecognized(kind.to_string()),
            }
        }
        "permission.replied" => {
            return data["requestID"].as_str().map_or_else(
                || Translated::Unrecognized(kind.to_string()),
                |id| Translated::Replied(id.to_string()),
            )
        }
        "form.replied" | "form.cancelled" => return Translated::Ignore,
        _ => None,
    };
    match read {
        Some(body) => Translated::Event(Box::new(body)),
        None => Translated::Unrecognized(kind.to_string()),
    }
}

fn text(value: &Value) -> Option<String> {
    value
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .map(str::to_string)
}

/// The session's directory as the plugin read it, else the event's own.
fn directory(envelope: &Value) -> String {
    text(&envelope["directory"])
        .or_else(|| text(&envelope["event"]["location"]["directory"]))
        .unwrap_or_default()
}

fn pid(envelope: &Value) -> Option<u32> {
    envelope["agent_pid"]
        .as_u64()
        .and_then(|n| u32::try_from(n).ok())
}

fn state(envelope: &Value, session_id: &str, hook_event: &str) -> EventBody {
    EventBody {
        session_id: session_id.to_string(),
        cwd: directory(envelope),
        hook_event: hook_event.to_string(),
        message: None,
        notification_type: None,
        last_assistant_message: None,
        transcript_path: None,
        claude_pid: None,
        claude_starttime: None,
        agent: Some(Agent::Opencode.wire().to_string()),
        agent_pid: pid(envelope),
        agent_starttime: envelope["agent_starttime"].as_u64(),
        // The server's environment is that of whoever started it (AD-065).
        origin: None,
        generation_id: None,
    }
}

/// The tool is the `action`, the input the `resources` plus the call's
/// `metadata` when opencode sends it (the MCP arguments and the edit/write file
/// patches). The `save` patterns are what "always" would store, so they are the
/// rule the notification shows; with none there is no "Sempre permitir" (AD-027).
fn permission(envelope: &Value) -> Option<PermissionBody> {
    let data = &envelope["event"]["data"];
    let session_id = data["sessionID"].as_str()?;
    data["id"].as_str()?;
    let action = data["action"].as_str()?;
    let resources = data["resources"].as_array()?;
    let save: Vec<&str> = data["save"]
        .as_array()
        .map(|list| list.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let permission_suggestions = if save.is_empty() {
        Vec::new()
    } else {
        vec![json!({
            "type": "addRules",
            "behavior": "allow",
            "rules": [{ "toolName": action, "ruleContent": save.join(", ") }],
        })]
    };
    let mut input = json!({ "resources": resources });
    if let Some(metadata) = data.get("metadata") {
        input["metadata"] = metadata.clone();
    }
    Some(PermissionBody {
        session_id: session_id.to_string(),
        cwd: directory(envelope),
        hook_event: "PermissionRequest".to_string(),
        tool: action.to_string(),
        input,
        transcript_path: None,
        permission_suggestions,
        claude_pid: None,
        claude_starttime: None,
        agent: Some(Agent::Opencode.wire().to_string()),
        agent_pid: pid(envelope),
        agent_starttime: envelope["agent_starttime"].as_u64(),
        origin: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::procinfo::fake::{drop_tree, proc_tree};
    use crate::render;

    macro_rules! fixture {
        ($name:literal) => {
            include_str!(concat!(
                "../../tests/fixtures/agents/opencode/2.6.5/",
                $name,
                ".json"
            ))
        };
    }

    fn envelope(event: &str) -> Value {
        json!({
            "event": serde_json::from_str::<Value>(event).unwrap(),
            "directory": "/home/u/demo",
            "agent_pid": 30,
            "agent_starttime": 300,
            "text": "Pronto.",
        })
    }

    fn event(name: &str) -> EventBody {
        match translate(&envelope(name)) {
            Translated::Event(body) => *body,
            other => panic!("not an event: {other:?}"),
        }
    }

    fn assert_envelope_fields(body: &EventBody) {
        assert_eq!(body.agent(), Some(Agent::Opencode));
        assert_eq!(body.cwd, "/home/u/demo");
        assert_eq!(body.process(), (Some(30), Some(300)));
        assert_eq!(body.origin, None);
    }

    #[test]
    fn opencode_contract_v2_6_5_payloads_translate() {
        let started = event(fixture!("session.execution.started"));
        assert_envelope_fields(&started);
        assert_eq!(started.session_id, "ses_d698f4c2fffesMiyMRyvXUH9iY");
        assert_eq!(started.hook_event, "UserPromptSubmit");
        assert_eq!(started.last_assistant_message, None);

        for (name, session) in [
            (
                fixture!("session.execution.succeeded"),
                "ses_d698f4c2fffesMiyMRyvXUH9iY",
            ),
            (
                fixture!("session.execution.interrupted"),
                "ses_d698ef70bffekPi0OAEzPZar7g",
            ),
            (
                fixture!("session.execution.failed"),
                "ses_d697d712effexnzwwAPY3FlAkm",
            ),
        ] {
            let stop = event(name);
            assert_envelope_fields(&stop);
            assert_eq!(stop.session_id, session);
            assert_eq!(stop.hook_event, "Stop");
            assert_eq!(stop.last_assistant_message.as_deref(), Some("Pronto."));
        }

        let form = event(fixture!("form.created"));
        assert_envelope_fields(&form);
        assert_eq!(form.session_id, "ses_d698f2aeaffe1fKIA7NBSqutoD");
        assert_eq!(form.hook_event, "Notification");
        assert_eq!(
            form.notification_type.as_deref(),
            Some("elicitation_dialog")
        );
        assert_eq!(form.message.as_deref(), Some("Which color?"));

        let Translated::Permission(ask) = translate(&envelope(fixture!("permission.asked"))) else {
            panic!("permission.asked must be a request");
        };
        assert_eq!(ask.agent(), Some(Agent::Opencode));
        assert_eq!(ask.session_id, "ses_d698f4c2fffesMiyMRyvXUH9iY");
        assert_eq!(ask.cwd, "/home/u/demo");
        assert_eq!(ask.process(), (Some(30), Some(300)));
        assert_eq!(ask.tool, "shell");
        assert_eq!(render::body_subject(&ask), "touch /tmp/p/marker");
        assert_eq!(
            render::permission_plain(&ask),
            "shell: touch /tmp/p/marker\nSempre permitir: shell(touch *)"
        );

        match translate(&envelope(fixture!("permission.replied"))) {
            Translated::Replied(id) => assert_eq!(id, "per_29670b625001cjbB3kejMWHPaw"),
            other => panic!("not a reply: {other:?}"),
        }
    }

    #[test]
    fn opencode_and_opencode2_are_one_agent_labeled_opencode() {
        // Whichever binary runs, the server is one of these processes.
        for comm in ["opencode", "opencode2"] {
            let root = proc_tree(&format!("adapter-{comm}"), &[(30, comm, 1, 300)]);
            let body = event(fixture!("session.execution.started"));
            let (pid, starttime) = body.process();
            assert!(
                root.verified_agent(pid, starttime, body.agent().unwrap())
                    .is_some(),
                "{comm}"
            );
            assert_eq!(body.agent().unwrap().wire(), "opencode");
            assert_eq!(body.agent().unwrap().label(), "opencode");
            drop_tree(&root);
        }
        assert_eq!(Agent::from_wire("opencode2"), None);
    }

    #[test]
    fn opencode_text_with_no_reply_and_raw_newlines_is_a_clean_snippet() {
        let stop = |text: &str| {
            let mut e = envelope(fixture!("session.execution.succeeded"));
            e["text"] = json!(text);
            match translate(&e) {
                Translated::Event(body) => *body,
                other => panic!("not an event: {other:?}"),
            }
        };
        assert_eq!(
            render::snippet(&stop("Feito.\r\n\n\ttudo   certo\n"), None).as_deref(),
            Some("Feito. tudo certo")
        );
        assert_eq!(render::snippet(&stop("\nNO_REPLY\n"), None), None);
        assert_eq!(render::snippet(&stop(""), None), None);
    }

    #[test]
    fn unknown_event_shape_is_unrecognized() {
        for event in [
            r#"{"type":"session.execution.paused","data":{"sessionID":"s"}}"#,
            r#"{"type":"session.execution.started","data":{}}"#,
            r#"{"type":"form.created","data":{"sessionID":"s"}}"#,
            r#"{"type":"permission.asked","data":{"sessionID":"s","id":"per_1"}}"#,
            r#"{"type":"permission.replied","data":{"sessionID":"s"}}"#,
            r#"{"properties":{}}"#,
        ] {
            assert!(
                matches!(translate(&envelope(event)), Translated::Unrecognized(_)),
                "{event}"
            );
        }
        for known in ["form.replied", "form.cancelled"] {
            let event = format!(r#"{{"type":"{known}","data":{{}}}}"#);
            assert!(matches!(translate(&envelope(&event)), Translated::Ignore));
        }
    }

    macro_rules! fixture_267 {
        ($name:literal) => {
            include_str!(concat!(
                "../../tests/fixtures/agents/opencode/2.6.7/",
                $name,
                ".json"
            ))
        };
    }

    #[test]
    fn opencode_edit_and_write_carry_metadata_patch_to_the_render() {
        for (name, body, expected) in [
            (
                "edit",
                fixture_267!("permission.asked.edit"),
                "Alterações em work/file.txt: @@ -1,1 +1,1 @@\\n-old line\\n+new line",
            ),
            (
                "write",
                fixture_267!("permission.asked.write"),
                "Alterações em work/new.txt: @@ -0,0 +1,2 @@\\n+hello\\n+world",
            ),
        ] {
            let Translated::Permission(ask) = translate(&envelope(body)) else {
                panic!("{name} must be a request");
            };
            assert_eq!(ask.tool, "edit");
            assert!(ask.input.get("metadata").is_some(), "{name}");
            let text = render::permission_plain(&ask);
            assert!(text.contains(expected), "{name}: {text}");
            assert!(!text.contains("Index:"), "{name}: {text}");
            assert!(!text.contains("--- work/"), "{name}: {text}");
            assert!(!text.contains("+++ work/"), "{name}: {text}");
            assert!(text.contains("em qualquer arquivo"), "{name}: {text}");
            assert!(render::can_approve(&ask), "{name}");
        }
    }

    #[test]
    fn opencode_mcp_arguments_reach_the_render_and_generic_input_rules_apply() {
        let Translated::Permission(ask) =
            translate(&envelope(fixture_267!("permission.asked.mcp")))
        else {
            panic!("permission.asked.mcp must be a request");
        };
        assert_eq!(ask.tool, "demo_echo");
        assert_eq!(render::body_subject(&ask), r#"{"text":"hello from model"}"#);
        assert!(render::permission_plain(&ask)
            .contains("Sempre permitir: demo_echo com quaisquer argumentos"));
        assert!(!render::terminal_only(&ask));

        let mut empty = envelope(fixture_267!("permission.asked.mcp"));
        empty["event"]["data"]["metadata"]["input"] = json!({});
        let Translated::Permission(empty_args) = translate(&empty) else {
            panic!("must still be a request");
        };
        assert!(!render::terminal_only(&empty_args));
        assert!(render::can_approve(&empty_args));
        assert_eq!(render::body_subject(&empty_args), "sem argumentos");

        let mut missing = envelope(fixture_267!("permission.asked.mcp"));
        missing["event"]["data"]["metadata"] = json!({});
        let Translated::Permission(absent) = translate(&missing) else {
            panic!("must still be a request");
        };
        assert!(render::terminal_only(&absent));
        assert!(!render::can_approve(&absent));
    }
}
