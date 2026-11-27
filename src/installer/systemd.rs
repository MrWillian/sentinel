//! The systemd user unit that runs `sentinel daemon` (RF-02, design: installer).

use super::System;
use crate::config::Paths;
use std::path::{Path, PathBuf};

pub const UNIT: &str = "sentinel.service";

/// `$XDG_CONFIG_HOME/systemd/user/sentinel.service` (`~/.config/...` by default).
pub fn unit_file(paths: &Paths) -> PathBuf {
    let config_home = paths.config_dir.parent().unwrap_or(&paths.config_dir);
    config_home.join("systemd/user").join(UNIT)
}

pub fn unit_text(exe: &Path) -> String {
    let exe = exe.display().to_string();
    let exe = if exe.contains(char::is_whitespace) {
        format!("\"{exe}\"")
    } else {
        exe
    };
    format!(
        "[Unit]\n\
         Description=Sentinel: notificações do Claude Code\n\
         \n\
         [Service]\n\
         ExecStart={exe} daemon\n\
         Restart=on-failure\n\
         \n\
         [Install]\n\
         WantedBy=default.target\n"
    )
}

/// Writes the unit, enables it and restarts it; returns warnings (systemctl failures do not stop install).
pub fn install(paths: &Paths, exe: &Path, sys: &dyn System) -> Result<Vec<String>, String> {
    let file = unit_file(paths);
    let err = |e: std::io::Error| format!("não foi possível gravar {}: {e}", file.display());
    std::fs::create_dir_all(file.parent().expect("unit dir")).map_err(err)?;
    std::fs::write(&file, unit_text(exe)).map_err(err)?;
    let mut warnings = Vec::new();
    for args in [
        &["daemon-reload"][..],
        &["enable", UNIT],
        &["restart", UNIT],
    ] {
        if let Err(e) = sys.systemctl(args) {
            warnings.push(format!(
                "systemctl --user {} falhou ({e}); rode `sentinel daemon` manualmente",
                args.join(" ")
            ));
            break;
        }
    }
    Ok(warnings)
}

/// Disables and stops the unit, then removes it; returns warnings.
pub fn uninstall(paths: &Paths, sys: &dyn System) -> Vec<String> {
    let mut warnings = Vec::new();
    let file = unit_file(paths);
    if !file.exists() {
        return warnings;
    }
    if let Err(e) = sys.systemctl(&["disable", "--now", UNIT]) {
        warnings.push(format!(
            "systemctl --user disable --now {UNIT} falhou ({e})"
        ));
    }
    if let Err(e) = std::fs::remove_file(&file) {
        warnings.push(format!("não foi possível remover {}: {e}", file.display()));
    }
    let _ = sys.systemctl(&["daemon-reload"]);
    warnings
}
