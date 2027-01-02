//! What the Claude Code hook must not take for its own.

use serde_json::Value;

/// Cursor imports the hooks of `~/.claude/settings.json` and runs them with its
/// own payload. That one carries a `session_id` too, so `cursor_version` is
/// what tells it apart (AGE-19, spike section 1).
///
/// Grok Build also imports `~/.claude/settings.json` and sends its own native
/// envelope, with camelCase keys plus Claude's snake_case aliases. Identify it
/// only by fields Claude Code never sends: the camelCase common keys, or a
/// `promptId` without `transcript_path` (2.0.25; the turn events of 2.0.31 may
/// carry a `transcript_path`, and still have the camelCase keys). Event names
/// alone cannot tell them apart: `StopFailure` is also a Claude Code event and
/// must stay on Claude's path.
pub fn is_foreign_payload(payload: &Value) -> bool {
    let grok_turn = payload.get("promptId").is_some() && payload.get("transcript_path").is_none();
    payload.get("cursor_version").is_some()
        || grok_turn
        || ["hookEventName", "sessionId", "workspaceRoot"]
            .iter()
            .any(|key| payload.get(key).is_some())
}
