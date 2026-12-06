//! Desktop autostart entry for `sentinel-widget` (AD-012).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::Paths;

const NAME: &str = "sentinel-widget.desktop";
const ICON_SVG: &[u8] = include_bytes!("../../widget/assets/sentinel.svg");
const ICON_PNG: &[u8] = include_bytes!("../../widget/assets/sentinel-128.png");

pub fn desktop_file(paths: &Paths) -> PathBuf {
    paths
        .config_dir
        .parent()
        .unwrap_or(Path::new("/"))
        .join("autostart")
        .join(NAME)
}

pub fn icon_svg(paths: &Paths) -> PathBuf {
    paths
        .data_home
        .join("icons/hicolor/scalable/apps/sentinel.svg")
}

pub fn icon_png(paths: &Paths) -> PathBuf {
    paths
        .data_home
        .join("icons/hicolor/128x128/apps/sentinel.png")
}

/// Installs the autostart entry when `sentinel-widget` sits beside `sentinel`.
/// A missing widget is a warning, not a failure: the daemon install still stands.
pub fn install(paths: &Paths, sentinel_exe: &Path) -> Result<Vec<String>, String> {
    let Some(widget) = widget_exe(sentinel_exe) else {
        let file = desktop_file(paths);
        let mut warnings = Vec::new();
        if let Err(err) = fs::remove_file(&file) {
            if err.kind() != io::ErrorKind::NotFound {
                warnings.push(format!(
                    "widget não encontrado, autostart não criado ({err})"
                ));
            }
        }
        if warnings.is_empty() {
            warnings.push("widget não encontrado, autostart não criado".to_string());
        }
        warnings.extend(remove_icons(paths));
        return Ok(warnings);
    };
    let file = desktop_file(paths);
    write_bytes(&icon_svg(paths), ICON_SVG)?;
    write_bytes(&icon_png(paths), ICON_PNG)?;
    write_bytes(&file, desktop_text(&widget).as_bytes())?;
    Ok(Vec::new())
}

pub fn uninstall(paths: &Paths) -> Vec<String> {
    let mut warnings = Vec::new();
    match fs::remove_file(desktop_file(paths)) {
        Ok(()) => {}
        Err(err) if err.kind() == io::ErrorKind::NotFound => {}
        Err(err) => warnings.push(format!("autostart: {err}")),
    }
    warnings.extend(remove_icons(paths));
    warnings
}

pub fn desktop_text(widget_exe: &Path) -> String {
    format!(
        "[Desktop Entry]\nType=Application\nName=Sentinel\nExec={}\nIcon=sentinel\nX-GNOME-Autostart-enabled=true\n",
        quote(widget_exe)
    )
}

fn write_bytes(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)
            .map_err(|err| format!("não foi possível gravar {}: {err}", path.display()))?;
    }
    fs::write(path, bytes)
        .map_err(|err| format!("não foi possível gravar {}: {err}", path.display()))
}

fn remove_icons(paths: &Paths) -> Vec<String> {
    let mut warnings = Vec::new();
    for path in [icon_svg(paths), icon_png(paths)] {
        match fs::remove_file(&path) {
            Ok(()) => {}
            Err(err) if err.kind() == io::ErrorKind::NotFound => {}
            Err(err) => warnings.push(format!("ícone: {err}")),
        }
    }
    warnings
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
