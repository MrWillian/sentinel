//! What the Claude Code hook must not take for its own.

use serde_json::Value;

/// Cursor imports the hooks of `~/.claude/settings.json` and runs them with its
/// own payload. That one carries a `session_id` too, so `cursor_version` is
/// what tells it apart (AGE-19, spike section 1).
pub fn is_foreign_payload(payload: &Value) -> bool {
    payload.get("cursor_version").is_some()
}
