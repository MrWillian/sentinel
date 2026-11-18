//! Pure functions that decide what the user sees (design: render).

use crate::protocol::{NotificationSpec, PermissionBody, Urgency};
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
/// "Sempre permitir" button only when Claude Code sent suggestions.
pub fn permission(body: &PermissionBody, display_name: &str) -> NotificationSpec {
    let subject = truncate(&subject(&body.tool, &body.input), LIMIT);
    let mut actions = vec![action("approve", "Aprovar"), action("deny", "Negar")];
    if !body.permission_suggestions.is_empty() {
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
    fn subject_is_escaped_plain_text() {
        let cmd = "echo <b>x</b> && cat a > b\nnext line";
        let n = permission(&perm("Bash", json!({ "command": cmd }), vec![]), "demo");
        assert!(n
            .body
            .contains("echo &lt;b&gt;x&lt;/b&gt; &amp;&amp; cat a &gt; b\nnext line"));
        assert!(!n.body.contains("<b>"));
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
            subject("WebFetch", &json!({ "url": "https://e.com", "prompt": "p" })),
            "https://e.com"
        );
        assert_eq!(subject("Grep", &json!({ "pattern": "fn main" })), "fn main");
        assert_eq!(
            subject("Task", &json!({ "description": "d" })),
            r#"{"description":"d"}"#
        );
    }
}
