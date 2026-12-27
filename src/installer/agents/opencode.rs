//! opencode integration: Sentinel plugin in `~/.config/opencode/plugins/sentinel.js`.

use crate::config::Paths;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const PLUGIN: &str = include_str!("opencode_plugin.js");

pub fn plugin_file(paths: &Paths) -> PathBuf {
    paths.home.join(".config/opencode/plugins/sentinel.js")
}

/// The line that says a `sentinel.js` is ours.
const MARKER: &str = "// @sentinel-plugin";

fn is_ours(bytes: &[u8]) -> bool {
    String::from_utf8_lossy(bytes)
        .lines()
        .any(|line| line.starts_with(MARKER))
}

/// Whether the opencode plugin file currently carries Sentinel's marker.
pub(crate) fn has_sentinel_plugin(paths: &Paths) -> bool {
    std::fs::read(plugin_file(paths)).is_ok_and(|bytes| is_ours(&bytes))
}

/// A `sentinel.js` that is a symlink belongs to the user, whatever it points to:
/// Sentinel never writes through it, replaces it, backs it up or removes it.
fn is_link(file: &Path) -> bool {
    std::fs::symlink_metadata(file).is_ok_and(|meta| meta.file_type().is_symlink())
}

/// Moves a `sentinel.js` that is not ours out of the way, never over an older
/// backup.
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
    let mut backup = file.with_file_name(format!("sentinel.js.sentinel-bak-{stamp}"));
    let mut n = 1;
    while std::fs::symlink_metadata(&backup).is_ok() {
        backup = file.with_file_name(format!("sentinel.js.sentinel-bak-{stamp}-{n}"));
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

/// Writes the plugin only when its content changed; third-party plugins stay
/// untouched. The warning says where a `sentinel.js` of the user's went, or that
/// it is a link and the plugin was not updated; then there is nothing to record.
pub fn install(paths: &Paths) -> Result<(Option<Value>, Option<String>), String> {
    let file = plugin_file(paths);
    if let Some(dir) = file.parent() {
        if dir.exists() && !dir.is_dir() {
            return Err(format!(
                "{} não é um diretório; nada foi alterado",
                dir.display()
            ));
        }
    }
    if is_link(&file) {
        return Ok((
            None,
            Some(format!(
                "{} é um link simbólico seu; o plugin do opencode não foi atualizado. Para o Sentinel gerenciar o arquivo, apague o link e rode `sentinel install` de novo",
                file.display()
            )),
        ));
    }
    if file.exists() && !file.is_file() {
        return Err(format!(
            "{} não é um arquivo; nada foi alterado",
            file.display()
        ));
    }
    let content = PLUGIN.as_bytes();
    let old = std::fs::read(&file);
    let mut warning = None;
    let exists = std::fs::symlink_metadata(&file).is_ok();
    if exists && !old.as_ref().is_ok_and(|old| is_ours(old)) {
        let backup = back_up(&file)?;
        warning = Some(format!(
            "{} não é do Sentinel; foi guardado em {} antes de gravar o plugin",
            file.display(),
            backup.display()
        ));
    }
    if warning.is_some() || old.map_or(true, |old| old != content) {
        super::write_bytes_atomic(&file, content)?;
    }
    Ok((Some(json!({ "file": file.display().to_string() })), warning))
}

/// Removes the plugin only when it is a regular file with our marker; a link or
/// an unmarked file stays and the warning says so.
pub fn uninstall(paths: &Paths) -> Result<Option<String>, String> {
    let file = plugin_file(paths);
    if is_link(&file) {
        return Ok(Some(format!(
            "{} é um link simbólico seu; o link e o alvo foram mantidos",
            file.display()
        )));
    }
    let bytes = match std::fs::read(&file) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("não foi possível ler {}: {e}", file.display())),
    };
    if !is_ours(&bytes) {
        return Ok(Some(format!(
            "{} não é do Sentinel; o arquivo foi mantido",
            file.display()
        )));
    }
    std::fs::remove_file(&file)
        .map_err(|e| format!("não foi possível remover {}: {e}", file.display()))?;
    Ok(None)
}
