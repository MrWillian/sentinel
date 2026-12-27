//! Cursor CLI integration: Sentinel hook entries in `~/.cursor/hooks.json`.

use crate::config::Paths;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// Only the two events that never block the Cursor action (AD-061).
pub const EVENTS: [&str; 2] = ["beforeSubmitPrompt", "stop"];

pub fn hooks_file(paths: &Paths) -> PathBuf {
    paths.home.join(".cursor/hooks.json")
}

/// `"<exe>" hook --agent cursor`, quoted so paths with spaces work.
pub fn hook_command(exe: &Path) -> String {
    format!("\"{}\" hook --agent cursor", exe.display())
}

/// Whether `~/.cursor/hooks.json` currently carries Sentinel's entries.
pub(crate) fn has_sentinel_hooks(paths: &Paths) -> bool {
    let Ok(raw) = std::fs::read(hooks_file(paths)) else {
        return false;
    };
    let Ok(value) = serde_json::from_slice::<Value>(&raw) else {
        return false;
    };
    let Some(hooks) = value.get("hooks").and_then(Value::as_object) else {
        return false;
    };
    EVENTS.iter().any(|event| {
        hooks
            .get(*event)
            .and_then(Value::as_array)
            .is_some_and(|entries| entries.iter().any(is_ours))
    })
}

fn is_ours(handler: &Value) -> bool {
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
        && args.trim() == "hook --agent cursor"
}

fn read_hooks(file: &Path) -> Result<Option<(Value, Vec<u8>)>, String> {
    let raw = match std::fs::read(file) {
        Ok(raw) => raw,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("não foi possível ler {}: {e}", file.display())),
    };
    let value: Value = serde_json::from_slice(&raw).map_err(|e| {
        format!(
            "{} não é JSON válido ({e}); nada foi alterado",
            file.display()
        )
    })?;
    if !value.is_object() {
        return Err(format!(
            "{} não contém um objeto JSON; nada foi alterado",
            file.display()
        ));
    }
    if let Some(hooks) = value.get("hooks") {
        let Some(events) = hooks.as_object() else {
            return Err(format!(
                "{}: \"hooks\" não é um objeto; nada foi alterado",
                file.display()
            ));
        };
        if let Some((event, _)) = events.iter().find(|(_, v)| !v.is_array()) {
            return Err(format!(
                "{}: \"hooks.{event}\" não é uma lista; nada foi alterado",
                file.display()
            ));
        }
    }
    Ok(Some((value, raw)))
}

/// Adds our entries at the end of `beforeSubmitPrompt` and `stop`, replacing an
/// older entry of ours in place; every third-party entry keeps its content and
/// relative order. JSON invalid: nothing is written.
pub fn install(paths: &Paths, exe: &Path) -> Result<Value, String> {
    let file = hooks_file(paths);
    let existing = read_hooks(&file)?;
    // The record means the target file itself was created by Sentinel, even if
    // the path was a dangling symlink before.
    let existed = existing.is_some();
    let raw = existing.as_ref().map(|(_, raw)| raw.clone());
    let original = existing.as_ref().map(|(value, _)| value.clone());
    let mut value = existing
        .map(|(value, _)| value)
        .unwrap_or_else(|| json!({ "version": 1 }));
    let root = value.as_object_mut().expect("object");
    let hooks = root
        .entry("hooks")
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .expect("hooks object");
    let command = hook_command(exe);
    let mut created_events = Vec::new();
    for event in EVENTS {
        if !hooks.contains_key(event) {
            created_events.push(event.to_string());
            hooks.insert(event.to_string(), json!([]));
        }
        let list = hooks
            .get_mut(event)
            .and_then(Value::as_array_mut)
            .expect("validated list");
        let mut replaced = false;
        let mut kept = Vec::with_capacity(list.len() + 1);
        for entry in list.drain(..) {
            if is_ours(&entry) {
                if !replaced {
                    let mut fresh = entry;
                    if let Some(obj) = fresh.as_object_mut() {
                        obj.insert("command".to_string(), json!(command));
                    } else {
                        fresh = json!({ "command": command });
                    }
                    kept.push(fresh);
                    replaced = true;
                }
            } else {
                kept.push(entry);
            }
        }
        if !replaced {
            kept.push(json!({ "command": command }));
        }
        *list = kept;
    }
    let changed = original.as_ref() != Some(&value);
    if changed {
        if let Some(raw) = &raw {
            crate::installer::write_backup(&file, raw)?;
        }
        super::write_json_atomic(&file, &value)?;
    }
    Ok(json!({
        "file": file.display().to_string(),
        "events": EVENTS,
        "created_file": !existed,
        "created_events": created_events,
    }))
}

/// Removes only our entries; third-party entries keep their content and order.
pub fn uninstall(paths: &Paths, record: Option<&Value>) -> Result<(), String> {
    let file = hooks_file(paths);
    let target = super::resolve_target(&file)?;
    let raw = match std::fs::read(&target) {
        Ok(raw) => raw,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(format!("não foi possível ler {}: {e}", file.display())),
    };
    let mut value: Value = serde_json::from_slice(&raw).map_err(|e| {
        format!(
            "{} não é JSON válido ({e}); nada foi alterado",
            file.display()
        )
    })?;
    let Some(root) = value.as_object_mut() else {
        return Err(format!(
            "{} não contém um objeto JSON; nada foi alterado",
            file.display()
        ));
    };
    let created_file = record
        .and_then(|record| record.get("created_file"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let created_events: Vec<String> = record
        .and_then(|record| record.get("created_events"))
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    if let Some(hooks) = root.get_mut("hooks").and_then(Value::as_object_mut) {
        for event in EVENTS {
            if let Some(list) = hooks.get_mut(event).and_then(Value::as_array_mut) {
                list.retain(|entry| !is_ours(entry));
            }
        }
        for event in &created_events {
            if hooks
                .get(event)
                .and_then(Value::as_array)
                .is_some_and(Vec::is_empty)
            {
                hooks.remove(event);
            }
        }
        if hooks.is_empty() {
            root.remove("hooks");
        }
    }
    let target_has_no_entries =
        root.get("hooks").is_none() && root.keys().all(|key| key == "version");
    if created_file && target_has_no_entries {
        match std::fs::remove_file(&target) {
            Ok(()) => return Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(format!("não foi possível remover {}: {e}", file.display())),
        }
    }
    if serde_json::from_slice::<Value>(&raw).ok().as_ref() != Some(&value) {
        super::write_json_atomic(&file, &value)?;
    }
    Ok(())
}
