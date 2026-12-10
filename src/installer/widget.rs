//! Whether `sentinel-widget` can run on this host (it links the system's GTK, unlike
//! `sentinel`), and starting and stopping it.

use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Lowest versions the released widget is built against and supports.
pub const REQUIRED: &str = "GTK 4.8 e libadwaita 1.2";

/// What the dynamic loader cannot resolve for `widget`; empty when it loads, or when `ldd`
/// cannot be run and there is no way to tell.
pub fn load_errors(widget: &Path) -> Vec<String> {
    match Command::new("ldd").arg("-r").arg(widget).output() {
        Ok(out) => parse_ldd(&format!(
            "{}\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )),
        Err(_) => Vec::new(),
    }
}

/// Reads `ldd -r`: missing libraries and versions, or else the unresolved symbols. With a
/// library missing, its symbols are unresolved too and naming them adds nothing.
fn parse_ldd(output: &str) -> Vec<String> {
    let mut missing = Vec::new();
    let mut symbols = Vec::new();
    for line in output.lines().map(str::trim) {
        if let Some(library) = line.strip_suffix("=> not found") {
            missing.push(library.trim().to_string());
        } else if let Some(rest) = line.strip_prefix("undefined symbol: ") {
            let name = rest.split([',', '\t', ' ']).next().unwrap_or(rest);
            symbols.push(format!("símbolo {name}"));
        } else if let Some((_, rest)) = line.split_once(": version `") {
            if let Some((version, _)) = rest.split_once("' not found") {
                missing.push(format!("versão {version}"));
            }
        }
    }
    if missing.is_empty() {
        symbols
    } else {
        missing
    }
}

/// The warning for a widget that does not load, naming at most five of the `errors`.
pub fn unloadable_warning(errors: &[String]) -> String {
    let mut named = errors
        .iter()
        .take(5)
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");
    if errors.len() > 5 {
        named.push_str(&format!(" e mais {}", errors.len() - 5));
    }
    format!(
        "sentinel-widget não carrega neste sistema e não foi instalado (falta: {named}). \
         O widget precisa de {REQUIRED} ou mais novos; hooks, daemon e notificações funcionam sem ele"
    )
}

/// Starts the widget in a session of its own, away from the terminal and its signals.
pub fn start(widget: &Path) -> Result<(), String> {
    let mut command = Command::new(widget);
    command
        .current_dir("/")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    // SAFETY: `setsid` is async-signal-safe and the closure touches no memory of the parent.
    unsafe {
        command.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    command
        .spawn()
        .map(drop)
        .map_err(|e| format!("não foi possível abrir {}: {e}", widget.display()))
}

/// Ends this user's processes running `widget` and waits for them to exit.
pub fn stop(widget: &Path) -> Result<(), String> {
    let uid = own_uid()?;
    terminate(
        || running(Path::new("/proc"), uid, widget),
        &widget.display().to_string(),
    )
}

/// Ends this user's `sentinel-widget` processes, from any path, and waits for them to exit.
pub fn stop_any() -> Result<(), String> {
    let uid = own_uid()?;
    terminate(|| running_any(Path::new("/proc"), uid), "sentinel-widget")
}

/// Whether this user has a `sentinel-widget` running.
pub fn any_running() -> bool {
    own_uid().is_ok_and(|uid| !running_any(Path::new("/proc"), uid).is_empty())
}

fn own_uid() -> Result<u32, String> {
    fs::metadata("/proc/self")
        .map(|m| m.uid())
        .map_err(|e| format!("não foi possível ler /proc: {e}"))
}

/// Sends `SIGTERM` to what `find` returns, until it returns nothing or three seconds pass.
fn terminate(find: impl Fn() -> Vec<u32>, what: &str) -> Result<(), String> {
    for pid in find() {
        // SAFETY: `kill` only takes the two integers; a pid that already exited returns an error.
        unsafe { libc::kill(pid as libc::pid_t, libc::SIGTERM) };
    }
    let start = Instant::now();
    while !find().is_empty() {
        if start.elapsed() > Duration::from_secs(3) {
            return Err(format!("{what} não encerrou em 3 s"));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Ok(())
}

/// The processes of `uid` whose executable is `widget`, replaced on disk or not.
pub fn running(proc_root: &Path, uid: u32, widget: &Path) -> Vec<u32> {
    // `/proc/<pid>/exe` is a resolved path.
    let resolved = match (widget.parent(), widget.file_name()) {
        (Some(dir), Some(name)) => fs::canonicalize(dir).map(|dir| dir.join(name)).ok(),
        _ => None,
    }
    .unwrap_or_else(|| widget.to_path_buf());
    let mut deleted = OsString::from(&resolved);
    deleted.push(" (deleted)");
    let deleted = PathBuf::from(deleted);
    processes(proc_root, uid, |exe| exe == resolved || exe == deleted)
}

/// The processes of `uid` whose executable file is named `sentinel-widget`.
pub fn running_any(proc_root: &Path, uid: u32) -> Vec<u32> {
    processes(proc_root, uid, |exe| {
        exe.file_name()
            .is_some_and(|name| name == "sentinel-widget" || name == "sentinel-widget (deleted)")
    })
}

fn processes(proc_root: &Path, uid: u32, matches: impl Fn(&Path) -> bool) -> Vec<u32> {
    let Ok(entries) = fs::read_dir(proc_root) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter_map(|entry| {
            let pid: u32 = entry.file_name().to_str()?.parse().ok()?;
            let owner = entry.metadata().ok()?.uid();
            let exe = fs::read_link(entry.path().join("exe")).ok()?;
            (owner == uid && matches(&exe)).then_some(pid)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_ldd_names_the_missing_libraries_only() {
        // From `ldd -r` of the widget on debian:12 without GTK.
        let output = "\tlinux-vdso.so.1 (0x0000737fa0944000)\n\
            \tlibgtk-4.so.1 => not found\n\
            \tlibadwaita-1.so.0 => not found\n\
            \tlibc.so.6 => /lib/x86_64-linux-gnu/libc.so.6 (0x0000737fa021e000)\n\
            undefined symbol: g_object_ref\t(/p/sentinel-widget)\n";
        assert_eq!(parse_ldd(output), ["libgtk-4.so.1", "libadwaita-1.so.0"]);
    }

    #[test]
    fn parse_ldd_names_symbols_and_versions_that_an_old_library_lacks() {
        let output = "\tlibgtk-4.so.1 => /lib/libgtk-4.so.1 (0x1)\n\
            undefined symbol: gtk_new_thing\t(/p/sentinel-widget)\n\
            undefined symbol: adw_new_thing, version LIBADWAITA_1_0\t(/p/sentinel-widget)\n";
        assert_eq!(
            parse_ldd(output),
            ["símbolo gtk_new_thing", "símbolo adw_new_thing"]
        );
        let output =
            "/p/w: /lib/x86_64-linux-gnu/libc.so.6: version `GLIBC_2.34' not found (required by /p/w)\n";
        assert_eq!(parse_ldd(output), ["versão GLIBC_2.34"]);
    }

    #[test]
    fn parse_ldd_of_a_widget_that_loads_is_empty() {
        let output = "\tlinux-vdso.so.1 (0x1)\n\tlibgtk-4.so.1 => /lib/libgtk-4.so.1 (0x2)\n";
        assert_eq!(parse_ldd(output), Vec::<String>::new());
    }

    #[test]
    fn unloadable_warning_caps_a_long_list() {
        let errors: Vec<String> = (1..=7).map(|n| format!("lib{n}")).collect();
        let warning = unloadable_warning(&errors);
        assert!(
            warning.contains("(falta: lib1, lib2, lib3, lib4, lib5 e mais 2)"),
            "{warning}"
        );
    }
}
