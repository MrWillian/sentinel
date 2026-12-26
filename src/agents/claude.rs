//! What the Claude Code hook must not take for its own.

use serde_json::Value;

/// Cursor imports the hooks of `~/.claude/settings.json` and runs them with its
/// own payload. That one carries a `session_id` too, so `cursor_version` is
/// what tells it apart (AGE-19, spike section 1).
///
/// Grok Build also imports `~/.claude/settings.json` and sends its own native
/// envelope, with camelCase keys plus Claude's snake_case aliases. The
/// camelCase common keys tell it apart from Claude Code's payload; taking it
/// as Claude's would create a session labeled Claude or answer a Grok prompt.
pub fn is_foreign_payload(payload: &Value) -> bool {
    let grok_event = matches!(
        payload.get("hook_event_name").and_then(Value::as_str),
        Some("StopFailure" | "StopCancelled")
    );
    payload.get("cursor_version").is_some()
        || grok_event
        || ["hookEventName", "sessionId", "workspaceRoot"]
            .iter()
            .any(|key| payload.get(key).is_some())
}
