//! Per-agent installation: the choice, detection and the installation record.

pub mod cursor;
pub mod grok;
pub mod opencode;

use crate::agent::Agent;
use crate::config::Paths;
use serde_json::{json, Value};
use std::ffi::OsStr;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

/// What the owner asked for with `--agent` and `--skip-agent`, recorded across installs.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Choice {
    pub include: Vec<Agent>,
    pub skip: Vec<Agent>,
}

impl Choice {
    /// Reads `agents.include` and `agents.skip`; an old record without `agents` is empty.
    pub fn from_record(record: &Value) -> Choice {
        Choice {
            include: read_agents(record, "include"),
            skip: read_agents(record, "skip"),
        }
    }
}

fn read_agents(record: &Value, key: &str) -> Vec<Agent> {
    record
        .get("agents")
        .and_then(|agents| agents.get(key))
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(Value::as_str)
                .filter_map(Agent::from_wire)
                .collect()
        })
        .unwrap_or_default()
}

/// Writes the `agents` block without touching `created_settings` or `empty_keys`.
pub fn write_record(record: &mut Value, choice: &Choice, integrated: Value) {
    if !record.is_object() {
        *record = json!({});
    }
    let names = |list: &[Agent]| -> Vec<&'static str> { list.iter().map(|a| a.wire()).collect() };
    record.as_object_mut().expect("object").insert(
        "agents".into(),
        json!({
            "include": names(&choice.include),
            "skip": names(&choice.skip),
            "integrated": integrated,
        }),
    );
}

/// Follows a symlink chain (including a dangling last target) so an atomic
/// write never replaces the link with a regular file.
pub(crate) fn resolve_target(file: &std::path::Path) -> Result<std::path::PathBuf, String> {
    let mut target = file.to_path_buf();
    for _ in 0..40 {
        let meta = match std::fs::symlink_metadata(&target) {
            Ok(meta) => meta,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(target),
            Err(e) => return Err(format!("não foi possível gravar {}: {e}", file.display())),
        };
        if !meta.file_type().is_symlink() {
            return Ok(target);
        }
        let link = std::fs::read_link(&target)
            .map_err(|e| format!("não foi possível gravar {}: {e}", file.display()))?;
        target = if link.is_absolute() {
            link
        } else {
            target
                .parent()
                .unwrap_or_else(|| std::path::Path::new("."))
                .join(link)
        };
    }
    Err(format!(
        "não foi possível gravar {}: muitos links simbólicos",
        file.display()
    ))
}

/// Writes `bytes` through a temp file in the same folder and rename, keeping the
/// existing file mode when there is one. A symlink stays a link: the target is
/// rewritten atomically in its own folder.
pub(crate) fn write_bytes_atomic(file: &std::path::Path, bytes: &[u8]) -> Result<(), String> {
    let target = resolve_target(file)?;
    let err = |e: std::io::Error| format!("não foi possível gravar {}: {e}", file.display());
    let dir = target.parent().expect("agent config has a parent");
    std::fs::create_dir_all(dir).map_err(err)?;
    let name = target
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("config");
    let tmp = dir.join(format!(".{name}.sentinel-tmp"));
    std::fs::write(&tmp, bytes).map_err(err)?;
    if let Ok(meta) = std::fs::metadata(&target) {
        std::fs::set_permissions(&tmp, meta.permissions()).map_err(err)?;
    }
    std::fs::rename(&tmp, &target).map_err(err)
}

/// Pretty JSON with a trailing newline, written atomically.
pub(crate) fn write_json_atomic(file: &std::path::Path, value: &Value) -> Result<(), String> {
    let mut text = serde_json::to_string_pretty(value).expect("serializable");
    text.push('\n');
    write_bytes_atomic(file, text.as_bytes())
}

/// Moves a file of an integration that is not ours out of the way, never over
/// an older backup. The backup name keeps the agent from loading it.
fn back_up(file: &Path) -> Result<PathBuf, String> {
    let now = time::OffsetDateTime::now_utc();
    let stamp = format!(
        "{:04}{:02}{:02}{:02}{:02}{:02}",
        now.year(),
        u8::from(now.month()),
        now.day(),
        now.hour(),
        now.minute(),
        now.second()
    );
    let name = file.file_name().and_then(OsStr::to_str).unwrap_or("config");
    let mut backup = file.with_file_name(format!("{name}.sentinel-bak-{stamp}"));
    let mut n = 1;
    while std::fs::symlink_metadata(&backup).is_ok() {
        backup = file.with_file_name(format!("{name}.sentinel-bak-{stamp}-{n}"));
        n += 1;
    }
    std::fs::rename(file, &backup).map_err(|e| {
        format!(
            "não foi possível fazer backup de {}: {e}; nada foi alterado",
            file.display()
        )
    })?;
    Ok(backup)
}

/// Applied set: `(detected ∪ include) − skip`, in the stable order of [`Agent::ALL`].
pub fn resolve(detected: &[Agent], choice: &Choice) -> Vec<Agent> {
    Agent::ALL
        .into_iter()
        .filter(|agent| {
            (detected.contains(agent) || choice.include.contains(agent))
                && !choice.skip.contains(agent)
        })
        .collect()
}

/// Agents present on this machine besides the base Claude. opencode: its config
/// folder or a binary. Cursor: the legacy CLI, or `~/.cursor` on a machine
/// without Grok (with Grok, the folder alone does not mean the Cursor). Grok:
/// its folder or a launcher that resolves to Grok Build.
pub fn detect(paths: &Paths, path_var: Option<&OsStr>, grok_home: Option<&Path>) -> Vec<Agent> {
    let mut detected = Vec::new();
    let opencode = paths.home.join(".config/opencode").exists()
        || on_path(path_var, &["opencode", "opencode2"]);
    if opencode {
        detected.push(Agent::Opencode);
    }
    let grok = grok_present(paths, path_var, grok_home);
    let cursor = legacy_cursor(paths, path_var) || (paths.home.join(".cursor").exists() && !grok);
    if cursor {
        detected.push(Agent::Cursor);
    }
    if grok {
        detected.push(Agent::Grok);
    }
    detected
}

fn grok_present(paths: &Paths, path_var: Option<&OsStr>, grok_home: Option<&Path>) -> bool {
    grok::home(paths, grok_home).is_dir()
        || cursor_launchers(path_var).1
        // The name `grok` is not proof: only where it leads to counts.
        || executables(path_var, &["grok"]).any(|file| is_grok_build(&file))
}

/// The Cursor CLI from before Grok Build: an installed version, or a
/// `cursor-agent`/`agent` launcher that is not Grok.
fn legacy_cursor(paths: &Paths, path_var: Option<&OsStr>) -> bool {
    let versions = paths.home.join(".local/share/cursor-agent/versions");
    let installed = std::fs::read_dir(versions)
        .is_ok_and(|entries| entries.flatten().any(|entry| entry.path().is_dir()));
    installed || cursor_launchers(path_var).0
}

/// `(legacy Cursor on PATH, Grok on PATH)` among the launchers both ship. A
/// path can hold both.
fn cursor_launchers(path_var: Option<&OsStr>) -> (bool, bool) {
    let mut legacy = false;
    let mut grok = false;
    for path in executables(path_var, &["cursor-agent", "agent"]) {
        if is_grok_binary(&path) {
            grok = true;
        } else {
            legacy = true;
        }
    }
    (legacy, grok)
}

/// Grok Build ships its launchers as links into `~/.grok` or to its
/// downloaded `agent-host` binary. Follow the links and look at the target,
/// never executing the binary.
fn is_grok_build(file: &Path) -> bool {
    let resolved = std::fs::canonicalize(file).unwrap_or_else(|_| file.to_path_buf());
    resolved
        .components()
        .any(|component| component.as_os_str() == OsStr::new(".grok"))
        || target_name(&resolved).starts_with("agent-host")
}

/// [`is_grok_build`] for `cursor-agent` and `agent`, where a target named after
/// Grok is enough.
fn is_grok_binary(file: &Path) -> bool {
    let resolved = std::fs::canonicalize(file).unwrap_or_else(|_| file.to_path_buf());
    is_grok_build(file) || target_name(&resolved).contains("grok")
}

fn target_name(file: &Path) -> String {
    file.file_name()
        .and_then(OsStr::to_str)
        .unwrap_or_default()
        .to_ascii_lowercase()
}

/// The executables named `names` in the folders of `PATH`.
fn executables<'a>(
    path_var: Option<&'a OsStr>,
    names: &'a [&'a str],
) -> impl Iterator<Item = PathBuf> + 'a {
    path_var
        .into_iter()
        .flat_map(std::env::split_paths)
        .flat_map(move |dir| names.iter().map(move |name| dir.join(name)))
        .filter(|path| is_executable(path))
}

fn on_path(path_var: Option<&OsStr>, names: &[&str]) -> bool {
    executables(path_var, names).next().is_some()
}

fn is_executable(path: &Path) -> bool {
    std::fs::metadata(path)
        .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Paths;
    use std::ffi::OsString;

    fn temp_paths(tag: &str) -> Paths {
        let root =
            std::env::temp_dir().join(format!("sentinel-agents-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        Paths::from_vars(Some(root.to_str().unwrap()), None, None)
    }

    #[test]
    fn resolve_is_detected_plus_include_minus_skip() {
        let choice = Choice {
            include: vec![Agent::Cursor],
            skip: vec![Agent::Opencode],
        };
        assert_eq!(
            resolve(&[Agent::Opencode], &choice),
            vec![Agent::Cursor],
            "detected opencode is skipped, included cursor stays even undetected"
        );
        assert_eq!(
            resolve(&[Agent::Claude, Agent::Opencode], &Choice::default()),
            vec![Agent::Claude, Agent::Opencode]
        );
        let skip_all_new = Choice {
            include: vec![Agent::Cursor],
            skip: vec![Agent::Cursor, Agent::Opencode],
        };
        assert_eq!(
            resolve(&[Agent::Opencode, Agent::Cursor], &skip_all_new),
            Vec::<Agent>::new()
        );
    }

    #[test]
    fn undetected_agent_is_left_out() {
        let paths = temp_paths("detect");
        let empty_bin = paths.home.join("empty-bin");
        std::fs::create_dir_all(&empty_bin).unwrap();
        let path_var: OsString = empty_bin.clone().into_os_string();
        assert!(detect(&paths, Some(&path_var), None).is_empty());
        assert!(resolve(&detect(&paths, None, None), &Choice::default()).is_empty());

        std::fs::create_dir_all(paths.home.join(".cursor")).unwrap();
        assert_eq!(detect(&paths, None, None), vec![Agent::Cursor]);
        assert!(!detect(&paths, None, None).contains(&Agent::Opencode));

        // A binary on PATH detects the agent even without its config folder.
        let bin = paths.home.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let opencode = bin.join("opencode2");
        std::fs::write(&opencode, b"#!/bin/sh\n").unwrap();
        let mut perms = std::fs::metadata(&opencode).unwrap().permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&opencode, perms).unwrap();
        let path_var: OsString = bin.into_os_string();
        let detected = detect(&paths, Some(&path_var), None);
        assert!(detected.contains(&Agent::Opencode), "{detected:?}");
        assert!(detected.contains(&Agent::Cursor), "{detected:?}");
        assert!(!resolve(&[], &Choice::default()).contains(&Agent::Opencode));
        let _ = std::fs::remove_dir_all(&paths.home);
    }

    #[test]
    fn old_install_record_without_agents_still_reads() {
        let old = json!({
            "created_settings": true,
            "empty_keys": ["/hooks"],
        });
        let choice = Choice::from_record(&old);
        assert_eq!(choice, Choice::default());

        let mut record = old.clone();
        let saved = Choice {
            include: vec![Agent::Cursor],
            skip: vec![Agent::Opencode],
        };
        write_record(
            &mut record,
            &saved,
            json!({ "cursor": { "file": "~/.cursor/hooks.json" } }),
        );
        assert_eq!(record["created_settings"], true);
        assert_eq!(record["empty_keys"], json!(["/hooks"]));
        assert_eq!(record["agents"]["include"], json!(["cursor"]));
        assert_eq!(record["agents"]["skip"], json!(["opencode"]));
        assert_eq!(Choice::from_record(&record), saved);
        assert_eq!(Choice::from_record(&json!({})), Choice::default());
    }
}
