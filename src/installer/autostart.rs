//! Desktop autostart entry for `sentinel-widget` (AD-012).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::Paths;

const NAME: &str = "sentinel-widget.desktop";

pub fn desktop_file(paths: &Paths) -> PathBuf {
    paths
        .config_dir
        .parent()
        .unwrap_or(Path::new("/"))
        .join("autostart")
        .join(NAME)
}

/// Installs the autostart entry when `sentinel-widget` sits beside `sentinel`.
/// A missing widget is a warning, not a failure: the daemon install still stands.
pub fn install(paths: &Paths, sentinel_exe: &Path) -> Result<Vec<String>, String> {
    let Some(widget) = widget_exe(sentinel_exe) else {
        return Ok(vec![
            "widget não encontrado, autostart não criado".to_string()
        ]);
    };
    let file = desktop_file(paths);
    let err = |e: io::Error| format!("não foi possível gravar {}: {e}", file.display());
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir).map_err(&err)?;
    }
    fs::write(&file, desktop_text(&widget)).map_err(err)?;
    Ok(Vec::new())
}

pub fn uninstall(paths: &Paths) -> Vec<String> {
    match fs::remove_file(desktop_file(paths)) {
        Ok(()) => Vec::new(),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Vec::new(),
        Err(err) => vec![format!("autostart: {err}")],
    }
}

pub fn desktop_text(widget_exe: &Path) -> String {
    format!(
        "[Desktop Entry]\nType=Application\nName=Sentinel\nExec={}\nX-GNOME-Autostart-enabled=true\n",
        quote(widget_exe)
    )
}

fn widget_exe(sentinel_exe: &Path) -> Option<PathBuf> {
    let widget = sentinel_exe.parent()?.join("sentinel-widget");
    widget.is_file().then_some(widget)
}

fn quote(path: &Path) -> String {
    let text = path.display().to_string();
    if text.contains(|c: char| c.is_whitespace()) {
        format!("\"{text}\"")
    } else {
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_a_path_with_spaces() {
        let text = desktop_text(Path::new("/opt/my tools/sentinel-widget"));
        assert!(text.contains("Exec=\"/opt/my tools/sentinel-widget\""));
        assert!(text.contains("Type=Application"));
    }
}
