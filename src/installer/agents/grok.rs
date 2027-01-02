//! Grok Build integration: Sentinel's own hook file, `hooks/sentinel.json` in
//! the Grok folder. Every other file in that folder belongs to someone else.

use crate::config::Paths;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// The four turn events (GRK-07).
pub const EVENTS: [&str; 4] = ["UserPromptSubmit", "Stop", "StopFailure", "StopCancelled"];
const ARGS: &str = "hook --agent grok";
/// A hook that exits with 2 blocks the user's prompt in Grok.
const NEVER_FAILS: &str = " || true";

/// `GROK_HOME` when it is an absolute path, `~/.grok` otherwise.
pub fn home(paths: &Paths, grok_home: Option<&Path>) -> PathBuf {
    match grok_home {
        Some(dir) if dir.is_absolute() => dir.to_path_buf(),
        _ => paths.home.join(".grok"),
    }
}

pub fn hooks_file(paths: &Paths, grok_home: Option<&Path>) -> PathBuf {
    home(paths, grok_home).join("hooks/sentinel.json")
}

/// The file the installation record names, or the one of this environment.
pub fn recorded_file(paths: &Paths, record: Option<&Value>, grok_home: Option<&Path>) -> PathBuf {
    record
        .and_then(|record| record.get("file"))
        .and_then(Value::as_str)
        .map(PathBuf::from)
        .unwrap_or_else(|| hooks_file(paths, grok_home))
}

pub fn hook_command(exe: &Path) -> String {
    format!("\"{}\" {ARGS}{NEVER_FAILS}", exe.display())
}

fn content(exe: &Path) -> String {
    let command = hook_command(exe);
    let hooks: serde_json::Map<String, Value> = EVENTS
        .iter()
        .map(|event| {
            let handler = json!({ "type": "command", "command": command, "timeout": 5 });
            (event.to_string(), json!([{ "hooks": [handler] }]))
        })
        .collect();
    let mut text = serde_json::to_string_pretty(&json!({ "hooks": hooks })).expect("serializable");
    text.push('\n');
    text
}

fn is_our_handler(handler: &Value) -> bool {
    let Some(command) = handler.get("command").and_then(Value::as_str) else {
        return false;
    };
    let command = command.trim();
    let command = command.strip_suffix(NEVER_FAILS).unwrap_or(command);
    let (program, args) = match command.strip_prefix('"') {
        Some(rest) => match rest.split_once('"') {
            Some(parts) => parts,
            None => return false,
        },
        None => command
            .split_once(char::is_whitespace)
            .unwrap_or((command, "")),
    };
    Path::new(program)
        .file_name()
        .is_some_and(|name| name == "sentinel")
        && args.trim() == ARGS
}

/// Ours: a hook file with at least one handler, and every handler a Sentinel one.
fn is_ours(bytes: &[u8]) -> bool {
    let Ok(value) = serde_json::from_slice::<Value>(bytes) else {
        return false;
    };
    let Some(events) = value.get("hooks").and_then(Value::as_object) else {
        return false;
    };
    let mut handlers = 0;
    for groups in events.values() {
        let Some(groups) = groups.as_array() else {
            return false;
        };
        for group in groups {
            let Some(list) = group.get("hooks").and_then(Value::as_array) else {
                return false;
            };
            if !list.iter().all(is_our_handler) {
                return false;
            }
            handlers += list.len();
        }
    }
    handlers > 0
}

/// Whether `file` is a regular file with only Sentinel's hooks.
pub(crate) fn has_sentinel_hooks(file: &Path) -> bool {
    !is_link(file) && std::fs::read(file).is_ok_and(|bytes| is_ours(&bytes))
}

/// A link is the user's, whatever it points to: never followed, replaced or
/// removed.
fn is_link(file: &Path) -> bool {
    std::fs::symlink_metadata(file).is_ok_and(|meta| meta.file_type().is_symlink())
}

/// Writes the hook file only when its content changes. A link is left alone and
/// there is nothing to record; a file that is not ours is backed up first.
pub fn install(file: &Path, exe: &Path) -> Result<(Option<Value>, Option<String>), String> {
    if is_link(file) {
        return Ok((
            None,
            Some(format!(
                "{} é um link simbólico seu; os hooks do Grok não foram gravados. Para o Sentinel gerenciar o arquivo, apague o link e rode `sentinel install` de novo",
                file.display()
            )),
        ));
    }
    let old = match std::fs::read(file) {
        Ok(old) => Some(old),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => {
            return Err(format!(
                "não foi possível ler {}: {e}; nada foi alterado",
                file.display()
            ))
        }
    };
    let mut warning = None;
    if old.as_ref().is_some_and(|old| !is_ours(old)) {
        let backup = super::back_up(file)?;
        warning = Some(format!(
            "{} tem conteúdo que não é do Sentinel; foi guardado em {} antes de gravar os hooks",
            file.display(),
            backup.display()
        ));
    }
    let content = content(exe);
    if warning.is_some() || old.as_deref() != Some(content.as_bytes()) {
        super::write_bytes_atomic(file, content.as_bytes())?;
    }
    Ok((Some(json!({ "file": file.display().to_string() })), warning))
}

/// Removes the hook file only when it is ours; otherwise it stays and the
/// warning says so.
pub fn uninstall(file: &Path) -> Result<Option<String>, String> {
    if is_link(file) {
        return Ok(Some(format!(
            "{} é um link simbólico seu; o link e o alvo foram mantidos",
            file.display()
        )));
    }
    let bytes = match std::fs::read(file) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("não foi possível ler {}: {e}", file.display())),
    };
    if !is_ours(&bytes) {
        return Ok(Some(format!(
            "{} tem conteúdo que não é do Sentinel; o arquivo foi mantido",
            file.display()
        )));
    }
    std::fs::remove_file(file)
        .map_err(|e| format!("não foi possível remover {}: {e}", file.display()))?;
    Ok(None)
}
