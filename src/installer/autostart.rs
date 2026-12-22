//! Desktop autostart entry for `sentinel-widget` (AD-012).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::{Paths, System};

const NAME: &str = "sentinel-widget.desktop";
const ICON_SVG: &[u8] = include_bytes!("../../widget/assets/sentinel.svg");
const ICON_PNG: &[u8] = include_bytes!("../../widget/assets/sentinel-128.png");
const ICON_SMALL: &[u8] = include_bytes!("../../widget/assets/sentinel-small.svg");
const ICON_SYMBOLIC: &[u8] = include_bytes!("../../widget/assets/sentinel-symbolic.svg");

pub fn desktop_file(paths: &Paths) -> PathBuf {
    paths
        .config_dir
        .parent()
        .unwrap_or(Path::new("/"))
        .join("autostart")
        .join(NAME)
}

fn hicolor(paths: &Paths) -> PathBuf {
    paths.data_home.join("icons/hicolor")
}

/// Every icon the install writes, under the user's `hicolor` theme, with its content (AD-066).
pub fn icons(paths: &Paths) -> [(PathBuf, &'static [u8]); 6] {
    let theme = hicolor(paths);
    [
        ("scalable/apps/sentinel.svg", ICON_SVG),
        ("128x128/apps/sentinel.png", ICON_PNG),
        ("16x16/apps/sentinel.svg", ICON_SMALL),
        ("24x24/apps/sentinel.svg", ICON_SMALL),
        ("32x32/apps/sentinel.svg", ICON_SMALL),
        ("symbolic/apps/sentinel-symbolic.svg", ICON_SYMBOLIC),
    ]
    .map(|(name, bytes)| (theme.join(name), bytes))
}

/// Installs the autostart entry when `sentinel-widget` sits beside `sentinel`.
/// A missing widget is a warning, not a failure: the daemon install still stands.
pub fn install(
    paths: &Paths,
    sentinel_exe: &Path,
    sys: &dyn System,
) -> Result<Vec<String>, String> {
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
        warnings.extend(remove_icons(paths, sys));
        return Ok(warnings);
    };
    let file = desktop_file(paths);
    for (path, bytes) in icons(paths) {
        write_bytes(&path, bytes)?;
    }
    write_bytes(&file, desktop_text(&widget).as_bytes())?;
    Ok(refresh_icons(paths, sys))
}

pub fn uninstall(paths: &Paths, sys: &dyn System) -> Vec<String> {
    let mut warnings = Vec::new();
    match fs::remove_file(desktop_file(paths)) {
        Ok(()) => {}
        Err(err) if err.kind() == io::ErrorKind::NotFound => {}
        Err(err) => warnings.push(format!("autostart: {err}")),
    }
    warnings.extend(remove_icons(paths, sys));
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

fn remove_icons(paths: &Paths, sys: &dyn System) -> Vec<String> {
    let mut warnings = Vec::new();
    let mut removed = false;
    for (path, _) in icons(paths) {
        match fs::remove_file(&path) {
            Ok(()) => removed = true,
            Err(err) if err.kind() == io::ErrorKind::NotFound => {}
            Err(err) => warnings.push(format!("ícone: {err}")),
        }
    }
    if removed {
        warnings.extend(refresh_icons(paths, sys));
    }
    warnings
}

/// Makes a running desktop see the icons that just changed. The theme directory's mtime is
/// what GTK and the shell watch, and a cache older than it is ignored. A cache is only rebuilt
/// where one already exists: creating one would hide icons that other programs add later.
fn refresh_icons(paths: &Paths, sys: &dyn System) -> Vec<String> {
    let theme = hicolor(paths);
    let mut warnings = Vec::new();
    // Before the rebuild, so that the new cache is not older than the directory.
    if let Err(err) = fs::File::open(&theme).and_then(|dir| dir.set_modified(SystemTime::now())) {
        warnings.push(format!("ícone: {}: {err}", theme.display()));
    }
    if theme.join("icon-theme.cache").is_file() {
        if let Err(err) = sys.update_icon_cache(&theme) {
            warnings.push(format!("cache de ícones não atualizado ({err})"));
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
