//! Adding and removing Sentinel entries in Claude Code's `settings.json` (design: installer).

use serde_json::{json, Map, Value};
use std::path::Path;

/// Hook events Sentinel listens to.
pub const EVENTS: [&str; 3] = ["PermissionRequest", "Notification", "Stop"];

/// Claude Code's own timeout for the `PermissionRequest` hook: the daemon's
/// timeout plus 10 s, so the daemon always decides first (RF-16).
pub fn permission_hook_timeout(timeout_secs: u64) -> u64 {
    timeout_secs + 10
}

/// `"<exe>" hook`, quoted so paths with spaces work.
pub fn hook_command(exe: &Path) -> String {
    format!("\"{}\" hook", exe.display())
}

/// True when the handler runs a binary named `sentinel` with the single argument `hook`.
pub fn is_ours(handler: &Value) -> bool {
    let Some(cmd) = handler.get("command").and_then(Value::as_str) else {
        return false;
    };
    let cmd = cmd.trim();
    let (program, args) = match cmd.strip_prefix('"') {
        Some(rest) => match rest.split_once('"') {
            Some((p, a)) => (p, a),
            None => return false,
        },
        None => cmd.split_once(char::is_whitespace).unwrap_or((cmd, "")),
    };
    Path::new(program)
        .file_name()
        .is_some_and(|n| n == "sentinel")
        && args.trim() == "hook"
}

/// Adds one Sentinel entry per event, after removing any earlier ones (idempotent).
pub fn add_hooks(settings: Value, exe: &Path, timeout_secs: u64) -> Value {
    let mut settings = remove_hooks(settings);
    if !settings.is_object() {
        settings = json!({});
    }
    let root = settings.as_object_mut().expect("object");
    let hooks = root
        .entry("hooks")
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .expect("hooks object");
    let command = hook_command(exe);
    for event in EVENTS {
        let group = if event == "PermissionRequest" {
            json!({
                "matcher": "*",
                "hooks": [{
                    "type": "command",
                    "command": command,
                    "timeout": permission_hook_timeout(timeout_secs),
                }]
            })
        } else {
            json!({ "hooks": [{ "type": "command", "command": command }] })
        };
        let groups = hooks.entry(event).or_insert_with(|| json!([]));
        if let Some(groups) = groups.as_array_mut() {
            groups.push(group);
        } else {
            *groups = json!([group]);
        }
    }
    settings
}

/// Removes Sentinel handlers; groups, events and `hooks` left empty are removed too.
pub fn remove_hooks(mut settings: Value) -> Value {
    let Some(hooks) = settings.get_mut("hooks").and_then(Value::as_object_mut) else {
        return settings;
    };
    let mut emptied = Vec::new();
    for (event, groups) in hooks.iter_mut() {
        let Some(list) = groups.as_array_mut() else {
            continue;
        };
        let before = list.len();
        let mut touched = false;
        for group in list.iter_mut() {
            if let Some(handlers) = group.get_mut("hooks").and_then(Value::as_array_mut) {
                let n = handlers.len();
                handlers.retain(|h| !is_ours(h));
                touched |= handlers.len() != n;
            }
        }
        if touched {
            list.retain(|g| {
                g.get("hooks")
                    .and_then(Value::as_array)
                    .is_none_or(|h| !h.is_empty())
            });
        }
        if before > 0 && list.is_empty() {
            emptied.push(event.clone());
        }
    }
    let removed_any = !emptied.is_empty();
    for event in emptied {
        hooks.remove(&event);
    }
    if removed_any && hooks.is_empty() {
        settings.as_object_mut().expect("object").remove("hooks");
    }
    settings
}

/// JSON pointers of empty containers that `remove_hooks` would drop after an
/// install: `/hooks` when it is `{}`, `/hooks/<event>` when it is `[]`.
pub fn empty_hook_keys(settings: &Value) -> Vec<String> {
    let Some(hooks) = settings.get("hooks").and_then(Value::as_object) else {
        return Vec::new();
    };
    let mut keys = Vec::new();
    if hooks.is_empty() {
        keys.push("/hooks".to_string());
    }
    for (event, groups) in hooks {
        if EVENTS.contains(&event.as_str()) && groups.as_array().is_some_and(Vec::is_empty) {
            keys.push(format!("/hooks/{event}"));
        }
    }
    keys
}

/// Recreates the empty containers recorded by `empty_hook_keys`.
pub fn restore_empty_keys(mut settings: Value, keys: &[String]) -> Value {
    if !settings.is_object() {
        return settings;
    }
    for key in keys {
        let mut parts = key.trim_start_matches('/').split('/');
        if parts.next() != Some("hooks") {
            continue;
        }
        let root = settings.as_object_mut().expect("object");
        let hooks = root
            .entry("hooks")
            .or_insert_with(|| Value::Object(Map::new()));
        if let (Some(event), Some(hooks)) = (parts.next(), hooks.as_object_mut()) {
            hooks.entry(event).or_insert_with(|| json!([]));
        }
    }
    settings
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXE: &str = "/opt/my tools/sentinel";

    #[test]
    fn permission_hook_timeout_is_timeout_plus_10() {
        for (timeout_secs, expected) in [(120, 130), (30, 40)] {
            let s = add_hooks(json!({}), Path::new(EXE), timeout_secs);
            let pr = &s["hooks"]["PermissionRequest"];
            assert_eq!(pr.as_array().unwrap().len(), 1);
            assert_eq!(pr[0]["matcher"], "*");
            assert_eq!(pr[0]["hooks"][0]["type"], "command");
            assert_eq!(
                pr[0]["hooks"][0]["command"],
                "\"/opt/my tools/sentinel\" hook"
            );
            assert_eq!(pr[0]["hooks"][0]["timeout"], expected);
            for event in ["Notification", "Stop"] {
                assert_eq!(
                    s["hooks"][event],
                    json!([{ "hooks": [{
                        "type": "command",
                        "command": "\"/opt/my tools/sentinel\" hook"
                    }] }])
                );
            }
        }
    }

    #[test]
    fn remove_hooks_drops_emptied_groups_and_events() {
        let ours = json!({ "type": "command", "command": "\"/x/sentinel\" hook" });
        let rtk = json!({ "type": "command", "command": "rtk hook claude" });
        let settings = json!({
            "model": "opus",
            "hooks": {
                "Stop": [
                    { "hooks": [ours.clone()] },
                    { "matcher": "", "hooks": [rtk.clone(), ours.clone()] }
                ],
                "PermissionRequest": [{ "matcher": "*", "hooks": [ours.clone()] }],
                "PreToolUse": [{ "matcher": "Bash", "hooks": [rtk.clone()] }]
            }
        });
        let out = remove_hooks(settings);
        assert_eq!(
            out,
            json!({
                "model": "opus",
                "hooks": {
                    "Stop": [{ "matcher": "", "hooks": [rtk.clone()] }],
                    "PreToolUse": [{ "matcher": "Bash", "hooks": [rtk] }]
                }
            })
        );

        // Only ours: `hooks` goes away entirely.
        let only = add_hooks(json!({ "model": "opus" }), Path::new(EXE), 120);
        assert_eq!(remove_hooks(only), json!({ "model": "opus" }));
    }

    #[test]
    fn is_ours_matches_only_sentinel_hook_commands() {
        let cmd = |c: &str| json!({ "type": "command", "command": c });
        for yes in [
            "\"/home/u/.local/bin/sentinel\" hook",
            "\"/opt/my tools/sentinel\" hook",
            "/usr/bin/sentinel hook",
            "sentinel hook",
        ] {
            assert!(is_ours(&cmd(yes)), "{yes}");
        }
        for no in [
            "rtk hook claude",
            "/usr/bin/sentinel daemon",
            "/usr/bin/sentinel hook --other",
            "/usr/bin/not-sentinel hook",
            "\"/opt/sentinel-old\" hook",
            "echo sentinel hook",
            "",
        ] {
            assert!(!is_ours(&cmd(no)), "{no}");
        }
        assert!(!is_ours(&json!({ "type": "command" })));
    }

    #[test]
    fn empty_hook_keys_are_recorded_and_restored() {
        let original = json!({ "hooks": {} });
        let keys = empty_hook_keys(&original);
        assert_eq!(keys, ["/hooks"]);
        let installed = add_hooks(original.clone(), Path::new(EXE), 120);
        let removed = remove_hooks(installed);
        assert_eq!(removed, json!({}));
        assert_eq!(restore_empty_keys(removed, &keys), original);

        let original = json!({ "hooks": { "Stop": [], "PreToolUse": [] } });
        let keys = empty_hook_keys(&original);
        assert_eq!(keys, ["/hooks/Stop"]);
        let removed = remove_hooks(add_hooks(original.clone(), Path::new(EXE), 120));
        assert_eq!(restore_empty_keys(removed, &keys), original);
    }
}
