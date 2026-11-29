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
        let file = desktop_file(paths);
        if let Err(err) = fs::remove_file(&file) {
            if err.kind() != io::ErrorKind::NotFound {
                return Ok(vec![format!(
                    "widget não encontrado, autostart não criado ({err})"
                )]);
            }
        }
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

/// Desktop Entry `Exec=` value. `%` is always `%%`. A reserved character is quoted,
/// and `"`, `` ` ``, `$` and `\` are escaped the way the spec requires inside quotes.
fn quote(path: &Path) -> String {
    let text = path.display().to_string();
    let needs_quotes = text.contains(|c: char| {
        c.is_whitespace()
            || matches!(
                c,
                '"' | '\''
                    | '\\'
                    | '>'
                    | '<'
                    | '~'
                    | '|'
                    | '&'
                    | ';'
                    | '$'
                    | '*'
                    | '?'
                    | '#'
                    | '('
                    | ')'
                    | '`'
            )
    });
    if !needs_quotes {
        return text.replace('%', "%%");
    }
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            // String unescape runs before quote unescape, so one path backslash
            // is four in the file and one `$` is `\\$`.
            '\\' => out.push_str("\\\\\\\\"),
            '$' => out.push_str("\\\\$"),
            '"' | '`' => {
                out.push('\\');
                out.push(c);
            }
            '%' => out.push_str("%%"),
            _ => out.push(c),
        }
    }
    out.push('"');
    out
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

    #[test]
    fn escapes_exec_reserved_characters() {
        let plain = desktop_text(Path::new("/opt/100%/sentinel-widget"));
        assert!(plain.contains("Exec=/opt/100%%/sentinel-widget\n"));
        let quoted = desktop_text(Path::new("/opt/a$b\"c\\d widget"));
        assert!(quoted.contains("Exec=\"/opt/a\\\\$b\\\"c\\\\\\\\d widget\""));
    }
}
