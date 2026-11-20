//! Pure functions that decide what the user sees (design: render).

use crate::protocol::{EventBody, NotificationSpec, PermissionBody, Urgency};
use serde_json::Value;

/// Visible-text limit for commands and excerpts (RF-10).
pub const LIMIT: usize = 200;

/// Keeps `s` when it has at most `max` chars; otherwise the first `max - 1` chars + "…".
pub fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max - 1).collect();
    out.push('…');
    out
}

/// The last `max` chars of `s`.
pub fn tail(s: &str, max: usize) -> String {
    let skip = s.chars().count().saturating_sub(max);
    s.chars().skip(skip).collect()
}

/// One visible unit per character of `s`: `\n`/`\r`/`\t` as two-char sequences,
/// other controls as `\u{xx}`, listed invisible/bidi characters as `\u{xxxx}`.
pub fn visible(s: &str) -> Vec<String> {
    s.chars().map(visible_unit).collect()
}

fn visible_unit(c: char) -> String {
    match c {
        '\n' => "\\n".into(),
        '\r' => "\\r".into(),
        '\t' => "\\t".into(),
        c if c.is_control() => format!("\\u{{{:02x}}}", u32::from(c)),
        '\u{200b}'..='\u{200f}'
        | '\u{202a}'..='\u{202e}'
        | '\u{2060}'..='\u{2064}'
        | '\u{2066}'..='\u{2069}'
        | '\u{feff}' => format!("\\u{{{:04x}}}", u32::from(c)),
        c => c.to_string(),
    }
}

/// Escapes the markup characters of a notification body so it shows as plain text.
pub fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// What the request is about: `command` for Bash, `file_path` for file tools,
/// `url`/`pattern` when present, else the compact JSON of the input.
pub fn subject(tool: &str, input: &Value) -> String {
    let field = |k: &str| input.get(k).and_then(Value::as_str).map(str::to_string);
    let picked = match tool {
        "Bash" => field("command"),
        "Edit" | "Write" | "Read" => field("file_path"),
        _ => None,
    };
    picked
        .or_else(|| field("url"))
        .or_else(|| field("pattern"))
        .unwrap_or_else(|| input.to_string())
}

/// Permission notification: session name, tool and truncated subject; the
/// "Sempre permitir" button only when Claude Code suggested an allow rule.
pub fn permission(body: &PermissionBody, display_name: &str) -> NotificationSpec {
    let subject = truncate(&subject(&body.tool, &body.input), LIMIT);
    let mut actions = vec![action("approve", "Aprovar"), action("deny", "Negar")];
    let allow_rule = body
        .permission_suggestions
        .iter()
        .any(|s| s["type"] == "addRules" && s["behavior"] == "allow");
    if allow_rule {
        actions.push(action("always", "Sempre permitir"));
    }
    NotificationSpec {
        title: display_name.to_string(),
        body: escape(&format!("{}: {}", body.tool, subject)),
        actions,
        urgency: Urgency::Critical,
        replaces_id: None,
    }
}

/// `Notification` types that tell the user a session waits for them (RF-12).
const WAITING_TYPES: [&str; 4] = [
    "idle_prompt",
    "elicitation_dialog",
    "elicitation_url_dialog",
    "agent_needs_input",
];

/// Status notification for `Stop` and the waiting `Notification` types; `None`
/// for every other event. `transcript_fallback` is the last assistant text from
/// the session JSONL, used when the event has no `last_assistant_message`.
pub fn status(
    event: &EventBody,
    display_name: &str,
    transcript_fallback: Option<&str>,
) -> Option<NotificationSpec> {
    let non_blank = |s: &&str| !s.trim().is_empty();
    let body = match event.hook_event.as_str() {
        "Stop" => event
            .last_assistant_message
            .as_deref()
            .filter(non_blank)
            .or(transcript_fallback.filter(non_blank))
            .map(|text| tail(text, LIMIT))
            .unwrap_or_else(|| "Turno encerrado.".to_string()),
        "Notification"
            if WAITING_TYPES.contains(&event.notification_type.as_deref().unwrap_or("")) =>
        {
            event.message.clone().unwrap_or_default()
        }
        _ => return None,
    };
    Some(NotificationSpec {
        title: display_name.to_string(),
        body: escape(&body),
        actions: vec![
            action("open", "Abrir sessão"),
            action("dismiss", "Dispensar"),
        ],
        urgency: Urgency::Normal,
        replaces_id: None,
    })
}

fn action(key: &str, label: &str) -> (String, String) {
    (key.to_string(), label.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn perm(tool: &str, input: Value, suggestions: Vec<Value>) -> PermissionBody {
        PermissionBody {
            session_id: "abc123".into(),
            cwd: "/home/user/demo".into(),
            hook_event: "PermissionRequest".into(),
            tool: tool.into(),
            input,
            transcript_path: None,
            permission_suggestions: suggestions,
            claude_pid: None,
        }
    }

    fn suggestion() -> Value {
        json!({
            "type": "addRules",
            "rules": [{ "toolName": "Bash", "ruleContent": "npm run test:*" }],
            "behavior": "allow",
            "destination": "localSettings"
        })
    }

    fn labels(n: &NotificationSpec) -> Vec<&str> {
        n.actions.iter().map(|(_, l)| l.as_str()).collect()
    }

    #[test]
    fn visible_escapes_newline_cr_tab() {
        assert_eq!(
            visible("a\nb\rc\td"),
            ["a", "\\n", "b", "\\r", "c", "\\t", "d"]
        );
    }

    #[test]
    fn visible_escapes_other_controls_as_hex() {
        assert_eq!(
            visible("\u{0001}\u{0007}\u{007f}\u{009f}"),
            ["\\u{01}", "\\u{07}", "\\u{7f}", "\\u{9f}"]
        );
    }

    #[test]
    fn visible_escapes_invisible_and_bidi_chars() {
        let chars = [
            '\u{200b}', '\u{200c}', '\u{200f}', '\u{202a}', '\u{202c}', '\u{202e}', '\u{2060}',
            '\u{2062}', '\u{2064}', '\u{2066}', '\u{2067}', '\u{2069}', '\u{feff}',
        ];
        let s: String = chars.iter().collect();
        let expected: Vec<String> = [
            "\\u{200b}",
            "\\u{200c}",
            "\\u{200f}",
            "\\u{202a}",
            "\\u{202c}",
            "\\u{202e}",
            "\\u{2060}",
            "\\u{2062}",
            "\\u{2064}",
            "\\u{2066}",
            "\\u{2067}",
            "\\u{2069}",
            "\\u{feff}",
        ]
        .into_iter()
        .map(str::to_string)
        .collect();
        assert_eq!(visible(&s), expected);
    }

    #[test]
    fn permission_has_session_tool_subject_and_three_buttons() {
        let body = perm(
            "Bash",
            json!({ "command": "npm run test", "description": "Run tests" }),
            vec![suggestion()],
        );
        let n = permission(&body, "demo");
        assert!(n.title.contains("demo"));
        assert!(n.body.contains("Bash"));
        assert!(n.body.contains("npm run test"));
        assert!(!n.body.contains("Run tests"));
        assert_eq!(labels(&n), ["Aprovar", "Negar", "Sempre permitir"]);
        let keys: Vec<&str> = n.actions.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(keys, ["approve", "deny", "always"]);
        assert_eq!(n.urgency, Urgency::Critical);

        // File tools show the path.
        let write = perm(
            "Write",
            json!({ "file_path": "/tmp/a.txt", "content": "secret" }),
            vec![],
        );
        let n = permission(&write, "demo");
        assert!(n.body.contains("Write"));
        assert!(n.body.contains("/tmp/a.txt"));
        assert!(!n.body.contains("secret"));
    }

    #[test]
    fn permission_truncates_subject_to_199_chars_plus_ellipsis() {
        let long = "a".repeat(250);
        let n = permission(&perm("Bash", json!({ "command": long }), vec![]), "demo");
        assert!(n.body.ends_with(&format!("{}…", "a".repeat(199))));
        assert!(!n.body.contains(&"a".repeat(200)));

        // Exactly 200 chars is shown whole.
        let exact = "b".repeat(200);
        let n = permission(&perm("Bash", json!({ "command": exact }), vec![]), "demo");
        assert!(n.body.ends_with(&"b".repeat(200)));
        assert!(!n.body.contains('…'));

        // The limit counts visible chars, before escaping.
        let amp = format!("{}&&&", "c".repeat(198));
        let n = permission(&perm("Bash", json!({ "command": amp }), vec![]), "demo");
        assert!(n.body.ends_with(&format!("{}&amp;…", "c".repeat(198))));

        assert_eq!(truncate(&"é".repeat(201), 200).chars().count(), 200);
    }

    #[test]
    fn permission_without_suggestions_has_only_two_buttons() {
        let n = permission(&perm("Bash", json!({ "command": "ls" }), vec![]), "demo");
        assert_eq!(labels(&n), ["Aprovar", "Negar"]);
    }

    #[test]
    fn permission_without_add_rules_suggestion_has_only_two_buttons() {
        let set_mode =
            json!({ "type": "setMode", "mode": "acceptEdits", "destination": "session" });
        let deny_rule = json!({
            "type": "addRules",
            "rules": [{ "toolName": "Bash", "ruleContent": "rm:*" }],
            "behavior": "deny",
            "destination": "localSettings"
        });
        for suggestions in [vec![set_mode.clone()], vec![set_mode, deny_rule]] {
            let body = perm("Bash", json!({ "command": "ls" }), suggestions.clone());
            let n = permission(&body, "demo");
            assert_eq!(labels(&n), ["Aprovar", "Negar"], "{suggestions:?}");
            assert!(n.actions.iter().all(|(k, _)| k != "always"));
        }
    }

    #[test]
    fn subject_is_escaped_plain_text() {
        let cmd = "echo <b>x</b> && cat a > b\nnext line";
        let n = permission(&perm("Bash", json!({ "command": cmd }), vec![]), "demo");
        assert!(n
            .body
            .contains("echo &lt;b&gt;x&lt;/b&gt; &amp;&amp; cat a &gt; b\nnext line"));
        assert!(!n.body.contains("<b>"));
    }

    fn event(
        hook: &str,
        ntype: Option<&str>,
        message: Option<&str>,
        last: Option<&str>,
    ) -> EventBody {
        EventBody {
            session_id: "abc123".into(),
            cwd: "/home/user/demo".into(),
            hook_event: hook.into(),
            message: message.map(Into::into),
            notification_type: ntype.map(Into::into),
            last_assistant_message: last.map(Into::into),
            transcript_path: None,
            claude_pid: None,
        }
    }

    fn two_buttons(n: &NotificationSpec) {
        assert_eq!(labels(n), ["Abrir sessão", "Dispensar"]);
        let keys: Vec<&str> = n.actions.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(keys, ["open", "dismiss"]);
        assert_eq!(n.urgency, Urgency::Normal);
    }

    #[test]
    fn stop_uses_last_200_chars_and_two_buttons() {
        let text = format!("{}{}", "x".repeat(50), "y".repeat(200));
        let n = status(&event("Stop", None, None, Some(&text)), "demo", None).unwrap();
        assert!(n.title.contains("demo"));
        assert_eq!(n.body, "y".repeat(200));
        two_buttons(&n);

        // The field wins over the transcript.
        let n = status(
            &event("Stop", None, None, Some("do campo")),
            "demo",
            Some("do jsonl"),
        )
        .unwrap();
        assert_eq!(n.body, "do campo");

        // Without the field, the transcript text is used, also cut to its last 200 chars.
        let jsonl = format!("{}{}", "j".repeat(10), "k".repeat(200));
        let n = status(&event("Stop", None, None, None), "demo", Some(&jsonl)).unwrap();
        assert_eq!(n.body, "k".repeat(200));

        // Short text is shown whole and escaped.
        let n = status(&event("Stop", None, None, Some("a < b")), "demo", None).unwrap();
        assert_eq!(n.body, "a &lt; b");
    }

    #[test]
    fn stop_without_text_uses_turno_encerrado() {
        for (last, fallback) in [(None, None), (Some(""), None), (Some("  "), Some("\n"))] {
            let n = status(&event("Stop", None, None, last), "demo", fallback).unwrap();
            assert_eq!(n.body, "Turno encerrado.");
            two_buttons(&n);
        }
    }

    #[test]
    fn waiting_notification_types_show_message_and_two_buttons() {
        for t in [
            "idle_prompt",
            "elicitation_dialog",
            "elicitation_url_dialog",
            "agent_needs_input",
        ] {
            let e = event(
                "Notification",
                Some(t),
                Some("Claude is waiting for your input"),
                None,
            );
            let n = status(&e, "demo", None).unwrap_or_else(|| panic!("{t} must notify"));
            assert!(n.title.contains("demo"));
            assert_eq!(n.body, "Claude is waiting for your input");
            two_buttons(&n);
        }
    }

    #[test]
    fn other_notification_types_produce_nothing() {
        for t in [
            Some("permission_prompt"),
            Some("auth_success"),
            Some("other"),
            None,
        ] {
            let e = event(
                "Notification",
                t,
                Some("Claude needs your permission to use Bash"),
                None,
            );
            assert!(status(&e, "demo", None).is_none(), "{t:?} must not notify");
        }
        assert!(status(
            &event("PreToolUse", None, Some("m"), Some("t")),
            "demo",
            None
        )
        .is_none());
    }

    #[test]
    fn subject_picks_command_path_url_pattern_or_json() {
        assert_eq!(subject("Bash", &json!({ "command": "ls -la" })), "ls -la");
        assert_eq!(
            subject("Edit", &json!({ "file_path": "/x.rs", "old_string": "a" })),
            "/x.rs"
        );
        assert_eq!(subject("Read", &json!({ "file_path": "/y" })), "/y");
        assert_eq!(
            subject(
                "WebFetch",
                &json!({ "url": "https://e.com", "prompt": "p" })
            ),
            "https://e.com"
        );
        assert_eq!(subject("Grep", &json!({ "pattern": "fn main" })), "fn main");
        assert_eq!(
            subject("Task", &json!({ "description": "d" })),
            r#"{"description":"d"}"#
        );
    }
}
