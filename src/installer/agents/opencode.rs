//! opencode integration: Sentinel plugin in `~/.config/opencode/plugins/sentinel.js`.

use crate::config::Paths;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::PathBuf;

const PLUGIN: &str = include_str!("opencode_plugin.js");

pub fn plugin_file(paths: &Paths) -> PathBuf {
    paths.home.join(".config/opencode/plugins/sentinel.js")
}

fn sha256_hex(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

/// Writes the plugin only when its content changed; third-party plugins stay untouched.
pub fn install(paths: &Paths) -> Result<Value, String> {
    let file = plugin_file(paths);
    if let Some(dir) = file.parent() {
        if dir.exists() && !dir.is_dir() {
            return Err(format!(
                "{} não é um diretório; nada foi alterado",
                dir.display()
            ));
        }
    }
    if file.exists() && !file.is_file() {
        return Err(format!(
            "{} não é um arquivo; nada foi alterado",
            file.display()
        ));
    }
    let content = PLUGIN.as_bytes();
    let changed = std::fs::read(&file).map_or(true, |old| old != content);
    if changed {
        super::write_bytes_atomic(&file, content)?;
    }
    Ok(json!({
        "file": file.display().to_string(),
        "sha256": sha256_hex(content),
    }))
}

/// Removes the plugin only when it still has the content recorded by install.
pub fn uninstall(paths: &Paths, record: Option<&Value>) -> Result<(), String> {
    let file = plugin_file(paths);
    let bytes = match std::fs::read(&file) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(format!("não foi possível ler {}: {e}", file.display())),
    };
    let expected = record
        .and_then(|record| record.get("sha256"))
        .and_then(Value::as_str)
        .map(str::to_string)
        .unwrap_or_else(|| sha256_hex(PLUGIN.as_bytes()));
    if sha256_hex(&bytes) != expected {
        return Ok(());
    }
    std::fs::remove_file(&file)
        .map_err(|e| format!("não foi possível remover {}: {e}", file.display()))
}
