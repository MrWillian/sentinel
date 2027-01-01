//! `sentinel install` / `uninstall` with a temp HOME and a fake `System`
//! (P1 Instalação reversível; P2 Serviço AC 1, 3).

mod common;

use common::temp_paths;
use sentinel::config::{Config, Paths};
use sentinel::installer::{self, settings, systemd, widget, Stop, System};
use serde_json::{json, Value};
use std::ffi::OsString;
use std::io::Read;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

const EXISTING: &str = include_str!("fixtures/settings_existing.json");

struct FakeSystem {
    version: Option<String>,
    systemctl_fails: bool,
    /// 0-based index of the `systemctl` call that should fail.
    systemctl_fail_at: Option<usize>,
    /// Unit file whose presence is noted at each `systemctl` call.
    unit: Option<PathBuf>,
    /// Installed binary whose presence is noted at each `systemctl` call.
    bin: Option<PathBuf>,
    /// `systemctl --user` arguments, and whether the unit file existed then.
    calls: Mutex<Vec<(Vec<String>, bool)>>,
    bin_at_calls: Mutex<Vec<bool>>,
    path: Option<OsString>,
    /// What the load check reports for any widget.
    widget_errors: Vec<String>,
    display: bool,
    /// `stop`/`stop-any`/`start`, the installed path, and the file's content at that moment.
    widget_calls: Mutex<Vec<WidgetCall>>,
    /// Whether some widget is already running.
    widget_running: bool,
    /// What `sentinel.service` reports to `is-active` and `is-enabled`.
    daemon_active: bool,
    daemon_enabled: bool,
    /// `"stop"` or `"start"`: that operation fails.
    widget_fails: Option<&'static str>,
    /// Theme directories whose icon cache was asked to be rebuilt.
    icon_cache_updates: Mutex<Vec<PathBuf>>,
    icon_cache_fails: bool,
}

impl FakeSystem {
    fn new(version: Option<&str>) -> FakeSystem {
        FakeSystem {
            version: version.map(String::from),
            systemctl_fails: false,
            systemctl_fail_at: None,
            unit: None,
            bin: None,
            calls: Mutex::new(Vec::new()),
            bin_at_calls: Mutex::new(Vec::new()),
            path: None,
            widget_errors: Vec::new(),
            display: true,
            widget_calls: Mutex::new(Vec::new()),
            widget_running: false,
            daemon_active: false,
            daemon_enabled: false,
            widget_fails: None,
            icon_cache_updates: Mutex::new(Vec::new()),
            icon_cache_fails: false,
        }
    }

    fn calls(&self) -> Vec<(Vec<String>, bool)> {
        self.calls.lock().unwrap().clone()
    }

    fn cache_updates(&self) -> Vec<PathBuf> {
        self.icon_cache_updates.lock().unwrap().clone()
    }

    fn bin_at_calls(&self) -> Vec<bool> {
        self.bin_at_calls.lock().unwrap().clone()
    }
}

impl System for FakeSystem {
    fn claude_version(&self) -> Option<String> {
        self.version.clone()
    }

    fn systemctl(&self, args: &[&str]) -> Result<(), String> {
        let unit_exists = self.unit.as_ref().is_some_and(|u| u.exists());
        let bin_exists = self.bin.as_ref().is_some_and(|b| b.exists());
        let n = {
            let mut calls = self.calls.lock().unwrap();
            calls.push((args.iter().map(|a| a.to_string()).collect(), unit_exists));
            self.bin_at_calls.lock().unwrap().push(bin_exists);
            calls.len() - 1
        };
        if self.systemctl_fails || self.systemctl_fail_at == Some(n) {
            Err("systemctl indisponível".into())
        } else {
            Ok(())
        }
    }

    fn daemon_active(&self) -> bool {
        self.daemon_active
    }

    fn daemon_enabled(&self) -> bool {
        self.daemon_enabled
    }

    fn update_icon_cache(&self, theme_dir: &Path) -> Result<(), String> {
        self.icon_cache_updates
            .lock()
            .unwrap()
            .push(theme_dir.to_path_buf());
        if self.icon_cache_fails {
            Err("gtk-update-icon-cache falhou".into())
        } else {
            Ok(())
        }
    }

    fn path_var(&self) -> Option<OsString> {
        self.path.clone()
    }

    fn widget_load_errors(&self, _path: &Path) -> Vec<String> {
        self.widget_errors.clone()
    }

    fn has_display(&self) -> bool {
        self.display
    }

    fn widget_running(&self) -> bool {
        self.widget_running
    }

    fn stop_widget(&self, path: &Path, which: Stop) -> Result<(), String> {
        let what = match which {
            Stop::Installed => "stop",
            Stop::Any => "stop-any",
        };
        self.note_widget(what, path);
        match self.widget_fails {
            Some("stop") => Err("não encerrou".into()),
            _ => Ok(()),
        }
    }

    fn start_widget(&self, path: &Path) -> Result<(), String> {
        self.note_widget("start", path);
        match self.widget_fails {
            Some("start") => Err("não abriu".into()),
            _ => Ok(()),
        }
    }
}

type WidgetCall = (&'static str, PathBuf, Option<Vec<u8>>);

impl FakeSystem {
    fn note_widget(&self, what: &'static str, path: &Path) {
        let content = std::fs::read(path).ok();
        self.widget_calls
            .lock()
            .unwrap()
            .push((what, path.to_path_buf(), content));
    }

    fn widget_calls(&self) -> Vec<WidgetCall> {
        self.widget_calls.lock().unwrap().clone()
    }
}

fn ok_system() -> FakeSystem {
    FakeSystem::new(Some("2.1.326 (Claude Code)"))
}

/// Temp HOME with `~/.claude/settings.json` holding `settings`, when given.
fn home_with(tag: &str, settings: Option<&str>) -> Paths {
    let paths = temp_paths(tag);
    std::fs::create_dir_all(paths.home.join(".claude")).unwrap();
    if let Some(s) = settings {
        std::fs::write(settings_path(&paths), s).unwrap();
    }
    paths
}

fn settings_path(paths: &Paths) -> PathBuf {
    paths.home.join(".claude/settings.json")
}

fn read_json(path: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// A real file to copy; `place` cannot source a path that does not exist.
fn source_bin(paths: &Paths) -> PathBuf {
    let src = paths.home.join("build/sentinel");
    if !src.exists() {
        std::fs::create_dir_all(src.parent().unwrap()).unwrap();
        std::fs::write(&src, b"sentinel-src-bin").unwrap();
    }
    src
}

fn install(paths: &Paths, sys: &FakeSystem) -> installer::Report {
    installer::install(paths, &Config::default(), &source_bin(paths), sys).unwrap()
}

/// Files in `~/.claude` whose name starts with `settings.json.sentinel-bak-`.
fn backups(paths: &Paths) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(paths.home.join(".claude"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| {
            p.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("settings.json.sentinel-bak-")
        })
        .collect();
    v.sort();
    v
}

/// Every hook handler of `event` whose command is `sentinel hook`.
fn sentinel_handlers(s: &Value, event: &str) -> Vec<Value> {
    s["hooks"][event]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|g| g["hooks"].as_array())
        .flatten()
        .filter(|h| settings::is_ours(h))
        .cloned()
        .collect()
}

fn hook_command(paths: &Paths) -> String {
    format!("\"{}\" hook", paths.bin_file().display())
}

/// The three entries install adds, with the default timeout (120 + 10).
fn sentinel_entries(paths: &Paths) -> Value {
    let command = hook_command(paths);
    json!({
        "PermissionRequest": [{
            "matcher": "*",
            "hooks": [{ "type": "command", "command": command.as_str(), "timeout": 130 }]
        }],
        "Notification": [{ "hooks": [{ "type": "command", "command": command.as_str() }] }],
        "Stop": [{ "hooks": [{ "type": "command", "command": command.as_str() }] }],
        "StopFailure": [{ "hooks": [{ "type": "command", "command": command.as_str() }] }],
        "UserPromptSubmit": [{ "hooks": [{ "type": "command", "command": command.as_str() }] }]
    })
}

#[test]
fn install_writes_timestamped_backup() {
    let paths = home_with("backup", Some(EXISTING));
    let report = install(&paths, &ok_system());

    let found = backups(&paths);
    assert_eq!(found.len(), 1, "{found:?}");
    let name = found[0].file_name().unwrap().to_string_lossy().to_string();
    let stamp = name.strip_prefix("settings.json.sentinel-bak-").unwrap();
    // AAAAMMDD-HHMMSS
    assert_eq!(stamp.len(), 15, "{name}");
    assert_eq!(&stamp[8..9], "-");
    assert!(stamp[..8]
        .chars()
        .chain(stamp[9..].chars())
        .all(|c| c.is_ascii_digit()));
    // Identical to the settings before install.
    assert_eq!(std::fs::read(&found[0]).unwrap(), EXISTING.as_bytes());
    assert_eq!(report.backup.as_deref(), Some(found[0].as_path()));
    // And settings did change afterwards.
    assert_ne!(
        std::fs::read(settings_path(&paths)).unwrap(),
        EXISTING.as_bytes()
    );
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn install_adds_the_hooks_and_preserves_existing() {
    let paths = home_with("adds", Some(EXISTING));
    install(&paths, &ok_system());

    let mut expected: Value = serde_json::from_str(EXISTING).unwrap();
    for (event, entry) in sentinel_entries(&paths).as_object().unwrap() {
        // The fixture already has a UserPromptSubmit handler. Install keeps it.
        if expected["hooks"].get(event).is_some() {
            expected["hooks"][event]
                .as_array_mut()
                .unwrap()
                .extend(entry.as_array().unwrap().iter().cloned());
        } else {
            expected["hooks"][event] = entry.clone();
        }
    }
    assert_eq!(read_json(&settings_path(&paths)), expected);
    // Written with Claude Code's 2-space indentation.
    let text = std::fs::read_to_string(settings_path(&paths)).unwrap();
    assert!(text.starts_with("{\n  \""), "{text}");
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn install_twice_keeps_one_entry_per_event() {
    let paths = home_with("twice", Some(EXISTING));
    install(&paths, &ok_system());
    let first = read_json(&settings_path(&paths));
    install(&paths, &ok_system());
    let second = read_json(&settings_path(&paths));

    for event in settings::EVENTS {
        assert_eq!(sentinel_handlers(&second, event).len(), 1, "{event}");
    }
    assert_eq!(second, first);
    // The first backup (the original) is kept.
    assert_eq!(
        std::fs::read(&backups(&paths)[0]).unwrap(),
        EXISTING.as_bytes()
    );
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn install_creates_32_byte_token_with_mode_600() {
    let paths = home_with("token", Some(EXISTING));
    assert!(!paths.token_file().exists());
    install(&paths, &ok_system());

    let token = std::fs::read_to_string(paths.token_file()).unwrap();
    assert_eq!(hex::decode(token.trim()).unwrap().len(), 32);
    let mode = std::fs::metadata(paths.token_file())
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600);

    // An existing token is kept.
    install(&paths, &ok_system());
    assert_eq!(std::fs::read_to_string(paths.token_file()).unwrap(), token);
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn install_rejects_invalid_json_without_writing() {
    let invalid = "{ \"model\": \"opus\", \"hooks\": { ";
    let paths = home_with("invalid", Some(invalid));
    // An empty PATH: neither `claude` nor `systemctl` can run.
    let empty_bin = paths.home.join("empty-bin");
    std::fs::create_dir_all(&empty_bin).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_sentinel"))
        .arg("install")
        .env_clear()
        .env("PATH", &empty_bin)
        .env("HOME", &paths.home)
        .output()
        .unwrap();

    assert!(!out.status.success(), "{:?}", out.status);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("settings.json"), "{stderr}");
    assert!(stderr.contains("JSON"), "{stderr}");
    assert_eq!(
        std::fs::read(settings_path(&paths)).unwrap(),
        invalid.as_bytes()
    );
    let entries: Vec<_> = std::fs::read_dir(paths.home.join(".claude"))
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(entries, ["settings.json"]);
    assert!(!paths.token_file().exists());
    assert!(!paths.home.join(".local/bin").exists());
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn install_rejects_non_object_hooks_without_writing() {
    for (tag, original, key) in [
        (
            "hooks-null",
            r#"{"model":"opus","hooks":null}"#,
            "\"hooks\"",
        ),
        (
            "hooks-event-not-list",
            r#"{"model":"opus","hooks":{"Stop":{"matcher":""}}}"#,
            "\"hooks.Stop\"",
        ),
    ] {
        let paths = home_with(tag, Some(original));
        // An empty PATH: neither `claude` nor `systemctl` can run.
        let empty_bin = paths.home.join("empty-bin");
        std::fs::create_dir_all(&empty_bin).unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_sentinel"))
            .arg("install")
            .env_clear()
            .env("PATH", &empty_bin)
            .env("HOME", &paths.home)
            .output()
            .unwrap();

        assert!(!out.status.success(), "{tag}: {:?}", out.status);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(stderr.contains("settings.json"), "{tag}: {stderr}");
        assert!(stderr.contains(key), "{tag}: {stderr}");
        assert!(!stderr.contains("panicked"), "{tag}: {stderr}");
        assert_eq!(
            std::fs::read(settings_path(&paths)).unwrap(),
            original.as_bytes(),
            "{tag}"
        );
        let entries: Vec<_> = std::fs::read_dir(paths.home.join(".claude"))
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(entries, ["settings.json"], "{tag}");
        assert!(!paths.token_file().exists(), "{tag}");
        assert!(!paths.state_dir.join("install.json").exists(), "{tag}");
        let _ = std::fs::remove_dir_all(&paths.home);
    }
}

#[test]
fn install_creates_settings_when_missing() {
    let paths = home_with("missing", None);
    let report = install(&paths, &ok_system());
    assert_eq!(
        read_json(&settings_path(&paths)),
        json!({ "hooks": sentinel_entries(&paths) })
    );
    assert!(report.backup.is_none());
    assert!(backups(&paths).is_empty());

    // Uninstall leaves things as before: no settings file.
    installer::uninstall(&paths, &ok_system()).unwrap();
    assert!(!settings_path(&paths).exists());
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn uninstall_removes_only_sentinel_hooks() {
    let paths = home_with("only", Some(EXISTING));
    install(&paths, &ok_system());
    // The user adds handlers of their own next to ours after install.
    let mut s = read_json(&settings_path(&paths));
    let other = json!({ "type": "command", "command": "notify-send stop" });
    s["hooks"]["Stop"][0]["hooks"]
        .as_array_mut()
        .unwrap()
        .push(other.clone());
    let daemon_cmd =
        json!({ "type": "command", "command": "\"/opt/sentinel/bin/sentinel\" daemon" });
    s["hooks"]["Notification"]
        .as_array_mut()
        .unwrap()
        .push(json!({ "hooks": [daemon_cmd.clone()] }));
    std::fs::write(settings_path(&paths), s.to_string()).unwrap();

    installer::uninstall(&paths, &ok_system()).unwrap();
    let after = read_json(&settings_path(&paths));
    let mut expected: Value = serde_json::from_str(EXISTING).unwrap();
    expected["hooks"]["Stop"] = json!([{ "hooks": [other] }]);
    expected["hooks"]["Notification"] = json!([{ "hooks": [daemon_cmd] }]);
    assert_eq!(after, expected);
    for event in settings::EVENTS {
        assert!(sentinel_handlers(&after, event).is_empty(), "{event}");
    }
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn uninstall_restores_pre_install_json_except_allow_rules() {
    let rule = "Bash(npm run test:*)";
    for (tag, original) in [
        ("restore", EXISTING.to_string()),
        (
            "restore-empty",
            json!({ "model": "opus", "hooks": {} }).to_string(),
        ),
        (
            "restore-empty-group",
            json!({ "hooks": { "Stop": [{ "matcher": "", "hooks": [] }] } }).to_string(),
        ),
    ] {
        let paths = home_with(tag, Some(&original));
        install(&paths, &ok_system());
        // "Sempre permitir": Claude Code adds the rule to userSettings meanwhile.
        let mut s = read_json(&settings_path(&paths));
        let allow = s["permissions"]["allow"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let mut allow = allow;
        allow.push(json!(rule));
        s["permissions"]["allow"] = Value::Array(allow);
        std::fs::write(
            settings_path(&paths),
            serde_json::to_string_pretty(&s).unwrap(),
        )
        .unwrap();

        installer::uninstall(&paths, &ok_system()).unwrap();
        let mut after = read_json(&settings_path(&paths));
        let allow = after["permissions"]["allow"].as_array_mut().unwrap();
        assert_eq!(allow.last().unwrap(), rule, "{tag}");
        allow.pop();
        if allow.is_empty() {
            after["permissions"]
                .as_object_mut()
                .unwrap()
                .remove("allow");
            if after["permissions"].as_object().unwrap().is_empty() {
                after.as_object_mut().unwrap().remove("permissions");
            }
        }
        assert_eq!(
            after,
            serde_json::from_str::<Value>(&original).unwrap(),
            "{tag}"
        );
        let _ = std::fs::remove_dir_all(&paths.home);
    }
}

#[test]
fn install_warns_on_old_or_unknown_claude_version() {
    for (version, warns) in [
        (Some("2.1.325 (Claude Code)"), true),
        (Some("1.9.999 (Claude Code)"), true),
        (Some("Claude Code nightly"), true),
        (None, true),
        (Some("2.1.326 (Claude Code)"), false),
        (Some("2.2.0 (Claude Code)"), false),
    ] {
        let paths = home_with("version", Some(EXISTING));
        let report = install(&paths, &FakeSystem::new(version));
        let version_warnings: Vec<&String> = report
            .warnings
            .iter()
            .filter(|w| w.contains("2.1.326"))
            .collect();
        assert_eq!(
            !version_warnings.is_empty(),
            warns,
            "{version:?}: {:?}",
            report.warnings
        );
        // Installs anyway.
        let s = read_json(&settings_path(&paths));
        for event in settings::EVENTS {
            assert_eq!(sentinel_handlers(&s, event).len(), 1, "{version:?} {event}");
        }
        let _ = std::fs::remove_dir_all(&paths.home);
    }
}

#[test]
fn install_warns_on_other_permission_request_handler() {
    let mut s: Value = serde_json::from_str(EXISTING).unwrap();
    let paths = home_with("other", Some(EXISTING));
    let report = install(&paths, &ok_system());
    assert!(!report
        .warnings
        .iter()
        .any(|w| w.contains("PermissionRequest")));

    s["hooks"]["PermissionRequest"] =
        json!([{ "matcher": "Bash", "hooks": [{ "type": "command", "command": "guard.sh" }] }]);
    let paths2 = home_with("other2", Some(&s.to_string()));
    let report = install(&paths2, &ok_system());
    assert!(
        report
            .warnings
            .iter()
            .any(|w| w.contains("PermissionRequest")),
        "{:?}",
        report.warnings
    );
    assert_eq!(
        sentinel_handlers(&read_json(&settings_path(&paths2)), "PermissionRequest").len(),
        1
    );
    for p in [paths, paths2] {
        let _ = std::fs::remove_dir_all(&p.home);
    }
}

fn unit_path(paths: &Paths) -> PathBuf {
    paths.home.join(".config/systemd/user/sentinel.service")
}

fn args(call: &[&str]) -> Vec<String> {
    call.iter().map(|a| a.to_string()).collect()
}

#[test]
fn install_writes_and_enables_user_unit() {
    let paths = home_with("unit", Some(EXISTING));
    let sys = FakeSystem {
        unit: Some(unit_path(&paths)),
        path: Some(paths.home.join(".local/bin").into_os_string()),
        ..ok_system()
    };
    let report = install(&paths, &sys);
    assert_eq!(
        std::fs::read_to_string(unit_path(&paths)).unwrap(),
        systemd::unit_text(&paths.bin_file())
    );
    // `systemctl --user restart sentinel.service` once the unit is on disk.
    let calls = sys.calls();
    assert_eq!(
        calls.last().unwrap(),
        &(args(&["restart", "sentinel.service"]), true)
    );
    // The test binary has no sibling sentinel-widget, so autostart warns and skips.
    assert!(
        report
            .warnings
            .iter()
            .all(|w| w.contains("widget não encontrado")),
        "{:?}",
        report.warnings
    );

    // systemctl failing is a warning; the hooks stay installed.
    let paths2 = home_with("unit-fail", Some(EXISTING));
    let failing = FakeSystem {
        systemctl_fails: true,
        ..ok_system()
    };
    let report = install(&paths2, &failing);
    assert!(
        report.warnings.iter().any(|w| w.contains("systemctl")),
        "{:?}",
        report.warnings
    );
    assert!(unit_path(&paths2).exists());
    let s = read_json(&settings_path(&paths2));
    for event in settings::EVENTS {
        assert_eq!(sentinel_handlers(&s, event).len(), 1, "{event}");
    }
    for p in [paths, paths2] {
        let _ = std::fs::remove_dir_all(&p.home);
    }
}

#[test]
fn install_registers_user_prompt_submit_once() {
    let paths = home_with("prompt-hook", Some(EXISTING));
    install(&paths, &ok_system());
    install(&paths, &ok_system());
    let settings = read_json(&settings_path(&paths));
    assert_eq!(sentinel_handlers(&settings, "UserPromptSubmit").len(), 1);
    let sys = ok_system();
    installer::uninstall(&paths, &sys).unwrap();
    let after = read_json(&settings_path(&paths));
    assert!(
        sentinel_handlers(&after, "UserPromptSubmit").is_empty(),
        "{after}"
    );
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn uninstall_disables_and_removes_unit() {
    let paths = home_with("unit-off", Some(EXISTING));
    install(&paths, &ok_system());
    assert!(unit_path(&paths).exists());

    let sys = FakeSystem {
        unit: Some(unit_path(&paths)),
        ..ok_system()
    };
    installer::uninstall(&paths, &sys).unwrap();
    // Disabled (and stopped) while the unit still existed, then removed.
    assert!(sys
        .calls()
        .contains(&(args(&["disable", "--now", "sentinel.service"]), true)));
    assert!(!unit_path(&paths).exists());
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn install_creates_and_uninstall_removes_autostart() {
    let paths = home_with("autostart", Some(EXISTING));
    let bin = paths.home.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let sentinel = bin.join("sentinel");
    std::fs::write(&sentinel, b"").unwrap();
    let sys = ok_system();

    let missing = installer::install(&paths, &Config::default(), &sentinel, &sys).unwrap();
    assert!(
        missing
            .warnings
            .iter()
            .any(|w| w.contains("widget não encontrado")),
        "{:?}",
        missing.warnings
    );
    let desktop = installer::autostart::desktop_file(&paths);
    assert!(!desktop.exists());

    let widget = paths.bin_file().parent().unwrap().join("sentinel-widget");
    std::fs::create_dir_all(widget.parent().unwrap()).unwrap();
    std::fs::write(&widget, b"").unwrap();
    let created = installer::install(&paths, &Config::default(), &sentinel, &sys).unwrap();
    // PROD-28: with no widget beside the source, the installed one stays and install says so.
    let about_widget: Vec<_> = created
        .warnings
        .iter()
        .filter(|w| w.contains("widget"))
        .collect();
    assert_eq!(
        about_widget,
        [&not_updated_warning(&sentinel, &widget)],
        "{:?}",
        created.warnings
    );
    let text = std::fs::read_to_string(&desktop).unwrap();
    assert!(text.contains(&format!("Exec={}", widget.display())));
    assert!(widget.is_absolute());

    std::fs::remove_file(&widget).unwrap();
    let stale = installer::install(&paths, &Config::default(), &sentinel, &sys).unwrap();
    assert!(
        stale
            .warnings
            .iter()
            .any(|w| w.contains("widget não encontrado")),
        "{:?}",
        stale.warnings
    );
    assert!(
        !desktop.exists(),
        "reinstall left a desktop entry for a missing widget"
    );

    installer::uninstall(&paths, &sys).unwrap();
    assert!(!desktop.exists());
    let _ = std::fs::remove_dir_all(&paths.home);
}

fn icon_paths(paths: &Paths) -> Vec<PathBuf> {
    installer::autostart::icons(paths)
        .into_iter()
        .map(|(path, _)| path)
        .collect()
}

#[test]
fn install_writes_icon_and_desktop_icon_line() {
    let paths = home_with("app-icon", Some(EXISTING));
    let bin = paths.bin_file().parent().unwrap().to_path_buf();
    std::fs::create_dir_all(&bin).unwrap();
    let sentinel = bin.join("sentinel");
    let widget = bin.join("sentinel-widget");
    std::fs::write(&sentinel, b"sentinel").unwrap();
    std::fs::write(&widget, b"widget").unwrap();
    let sys = ok_system();

    install(&paths, &sys);
    install(&paths, &sys);

    let theme = paths.data_home.join("icons/hicolor");
    let small: &[u8] = include_bytes!("../docs/assets/icone-sentinel-pequeno.svg");
    let expected: [(&str, &[u8]); 6] = [
        (
            "scalable/apps/sentinel.svg",
            include_bytes!("../docs/assets/icone-sentinel.svg"),
        ),
        (
            "128x128/apps/sentinel.png",
            include_bytes!("../docs/assets/icone-sentinel-128.png"),
        ),
        ("16x16/apps/sentinel.svg", small),
        ("24x24/apps/sentinel.svg", small),
        ("32x32/apps/sentinel.svg", small),
        (
            "symbolic/apps/sentinel-symbolic.svg",
            include_bytes!("../widget/assets/sentinel-symbolic.svg"),
        ),
    ];
    for (name, bytes) in expected {
        assert_eq!(std::fs::read(theme.join(name)).unwrap(), bytes, "{name}");
    }
    assert_eq!(icon_paths(&paths).len(), expected.len());
    let desktop = std::fs::read_to_string(installer::autostart::desktop_file(&paths)).unwrap();
    assert_eq!(desktop.matches("Icon=sentinel").count(), 1);

    installer::uninstall(&paths, &sys).unwrap();
    assert!(icon_paths(&paths).iter().all(|path| !path.exists()));
    assert!(!installer::autostart::desktop_file(&paths).exists());
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn install_refreshes_the_icon_theme() {
    let paths = home_with("icon-cache", Some(EXISTING));
    let bin = paths.bin_file().parent().unwrap().to_path_buf();
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::write(bin.join("sentinel-widget"), b"widget").unwrap();
    let theme = paths.data_home.join("icons/hicolor");
    std::fs::create_dir_all(&theme).unwrap();
    let old = std::time::SystemTime::UNIX_EPOCH;
    let age = || {
        std::fs::File::open(&theme)
            .unwrap()
            .set_modified(old)
            .unwrap()
    };
    let mtime = || std::fs::metadata(&theme).unwrap().modified().unwrap();

    // No cache: the directory is touched and none is created.
    age();
    let sys = ok_system();
    install(&paths, &sys);
    assert!(mtime() > old);
    assert!(sys.cache_updates().is_empty());

    // An existing cache is rebuilt, on a reinstall and on uninstall.
    std::fs::write(theme.join("icon-theme.cache"), b"old").unwrap();
    age();
    let sys = ok_system();
    install(&paths, &sys);
    assert!(mtime() > old);
    assert_eq!(sys.cache_updates(), std::slice::from_ref(&theme));
    installer::uninstall(&paths, &sys).unwrap();
    assert_eq!(sys.cache_updates(), [theme.clone(), theme.clone()]);

    // A failing rebuild is a warning, not a failed install.
    let mut sys = ok_system();
    sys.icon_cache_fails = true;
    std::fs::write(bin.join("sentinel-widget"), b"widget").unwrap();
    let report = install(&paths, &sys);
    assert!(
        report
            .warnings
            .iter()
            .any(|w| w.contains("cache de ícones não atualizado")),
        "{:?}",
        report.warnings
    );
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn install_without_widget_removes_the_icons() {
    let paths = home_with("icon-gone", Some(EXISTING));
    let bin = paths.bin_file().parent().unwrap().to_path_buf();
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::write(bin.join("sentinel-widget"), b"widget").unwrap();
    let sys = ok_system();
    install(&paths, &sys);
    assert!(icon_paths(&paths).iter().all(|path| path.is_file()));

    std::fs::remove_file(bin.join("sentinel-widget")).unwrap();
    let again = installer::install(&paths, &Config::default(), &source_bin(&paths), &sys).unwrap();
    assert!(
        again
            .warnings
            .iter()
            .any(|warning| warning.contains("widget não encontrado")),
        "{:?}",
        again.warnings
    );
    assert!(icon_paths(&paths).iter().all(|path| !path.exists()));
    let _ = std::fs::remove_dir_all(&paths.home);
}

fn file_mode(path: &Path) -> u32 {
    std::fs::metadata(path).unwrap().permissions().mode() & 0o777
}

fn file_ino(path: &Path) -> u64 {
    std::fs::metadata(path).unwrap().ino()
}

#[test]
fn install_copies_binary_to_local_bin() {
    let paths = home_with("copy-bin", Some(EXISTING));
    let src = source_bin(&paths);
    install(&paths, &ok_system());
    let dest = paths.bin_file();
    assert_eq!(std::fs::read(&dest).unwrap(), std::fs::read(&src).unwrap());
    assert_eq!(file_mode(&dest), 0o755);
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn install_hooks_point_to_local_bin() {
    let paths = home_with("home with space", Some(EXISTING));
    install(&paths, &ok_system());
    let expected = hook_command(&paths);
    assert!(
        paths.home.to_string_lossy().contains(' '),
        "HOME must contain a space: {}",
        paths.home.display()
    );
    let s = read_json(&settings_path(&paths));
    for event in settings::EVENTS {
        let handlers = sentinel_handlers(&s, event);
        assert_eq!(handlers.len(), 1, "{event}");
        assert_eq!(handlers[0]["command"], expected, "{event}");
    }
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn install_unit_execs_local_bin() {
    for tag in ["unit-bin", "unit with space"] {
        let paths = home_with(tag, Some(EXISTING));
        install(&paths, &ok_system());
        let bin = paths.bin_file();
        let exec = if bin.to_string_lossy().contains(char::is_whitespace) {
            format!("ExecStart=\"{}\" daemon", bin.display())
        } else {
            format!("ExecStart={} daemon", bin.display())
        };
        let text = std::fs::read_to_string(unit_path(&paths)).unwrap();
        assert!(text.contains(&exec), "missing {exec:?} in {text}");
        let _ = std::fs::remove_dir_all(&paths.home);
    }
}

#[test]
fn install_from_local_bin_keeps_file() {
    let paths = home_with("from-local", Some(EXISTING));
    let dest = paths.bin_file();
    std::fs::create_dir_all(dest.parent().unwrap()).unwrap();
    std::fs::copy(source_bin(&paths), &dest).unwrap();
    let before = std::fs::read(&dest).unwrap();
    let ino = file_ino(&dest);
    installer::install(&paths, &Config::default(), &dest, &ok_system()).unwrap();
    assert_eq!(std::fs::read(&dest).unwrap(), before);
    assert_eq!(file_ino(&dest), ino);
    let s = read_json(&settings_path(&paths));
    for event in settings::EVENTS {
        assert_eq!(sentinel_handlers(&s, event).len(), 1, "{event}");
    }
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn install_replaces_existing_binary_by_rename() {
    let paths = home_with("replace-bin", Some(EXISTING));
    let dest = paths.bin_file();
    std::fs::create_dir_all(dest.parent().unwrap()).unwrap();
    std::fs::write(&dest, b"old-bytes").unwrap();
    let old_ino = file_ino(&dest);
    let mut old = std::fs::File::open(&dest).unwrap();
    let src = source_bin(&paths);
    install(&paths, &ok_system());
    assert_ne!(file_ino(&dest), old_ino);
    assert_eq!(std::fs::read(&dest).unwrap(), std::fs::read(&src).unwrap());
    let mut leftover = Vec::new();
    old.read_to_end(&mut leftover).unwrap();
    assert_eq!(leftover, b"old-bytes");
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn install_copy_failure_exits_nonzero_without_changes() {
    let paths = home_with("copy-fail", Some(EXISTING));
    std::fs::create_dir_all(paths.home.join(".local")).unwrap();
    std::fs::write(paths.home.join(".local/bin"), b"not-a-dir").unwrap();
    let empty_bin = paths.home.join("empty-bin");
    std::fs::create_dir_all(&empty_bin).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_sentinel"))
        .arg("install")
        .env_clear()
        .env("PATH", &empty_bin)
        .env("HOME", &paths.home)
        .output()
        .unwrap();
    assert!(!out.status.success(), "{:?}", out.status);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains(&paths.bin_file().display().to_string()),
        "{stderr}"
    );
    assert_eq!(
        std::fs::read(settings_path(&paths)).unwrap(),
        EXISTING.as_bytes()
    );
    assert!(!unit_path(&paths).exists());
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn install_warns_when_local_bin_not_in_path() {
    let paths = home_with("nopath", Some(EXISTING));
    let mut missing = ok_system();
    missing.path = Some("/usr/bin".into());
    let report = install(&paths, &missing);
    let folder = paths.home.join(".local/bin");
    assert!(
        report
            .warnings
            .iter()
            .any(|w| w.contains(&folder.display().to_string())),
        "{:?}",
        report.warnings
    );
    assert!(paths.bin_file().exists());

    let paths2 = home_with("withpath", Some(EXISTING));
    let mut present = ok_system();
    present.path = Some(paths2.home.join(".local/bin").into_os_string());
    let report = install(&paths2, &present);
    let folder2 = paths2.home.join(".local/bin");
    assert!(
        report
            .warnings
            .iter()
            .all(|w| !w.contains(&folder2.display().to_string())),
        "{:?}",
        report.warnings
    );
    for p in [paths, paths2] {
        let _ = std::fs::remove_dir_all(&p.home);
    }
}

#[test]
fn install_prints_installed_binary_path() {
    let paths = home_with("print-bin", Some(EXISTING));
    let empty_bin = paths.home.join("empty-bin");
    std::fs::create_dir_all(&empty_bin).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_sentinel"))
        .arg("install")
        .env_clear()
        .env("PATH", &empty_bin)
        .env("HOME", &paths.home)
        .output()
        .unwrap();
    assert!(out.status.success(), "{:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    let line = format!("Binário: {}", paths.bin_file().display());
    assert!(stdout.contains(&line), "{stdout}");
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn install_restarts_unit_after_enable() {
    let paths = home_with("restart", Some(EXISTING));
    let sys = FakeSystem {
        unit: Some(unit_path(&paths)),
        ..ok_system()
    };
    install(&paths, &sys);
    assert_eq!(
        sys.calls(),
        vec![
            (args(&["daemon-reload"]), true),
            (args(&["enable", "sentinel.service"]), true),
            (args(&["restart", "sentinel.service"]), true),
        ]
    );
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn install_stops_systemctl_calls_after_first_failure() {
    let paths = home_with("ctl-fail", Some(EXISTING));
    let sys = FakeSystem {
        systemctl_fail_at: Some(1),
        unit: Some(unit_path(&paths)),
        ..ok_system()
    };
    let report = install(&paths, &sys);
    assert_eq!(
        sys.calls(),
        vec![
            (args(&["daemon-reload"]), true),
            (args(&["enable", "sentinel.service"]), true),
        ]
    );
    assert!(
        report
            .warnings
            .iter()
            .any(|w| w.contains("enable sentinel.service")),
        "{:?}",
        report.warnings
    );
    assert!(unit_path(&paths).exists());
    assert!(paths.bin_file().exists());
    let s = read_json(&settings_path(&paths));
    for event in settings::EVENTS {
        assert_eq!(sentinel_handlers(&s, event).len(), 1, "{event}");
    }
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn install_twice_leaves_only_sentinel_in_local_bin() {
    let paths = home_with("twice-bin", Some(EXISTING));
    install(&paths, &ok_system());
    let bin_dir = paths.home.join(".local/bin");
    std::fs::write(bin_dir.join(".sentinel.tmp"), b"stale-temp").unwrap();
    std::fs::write(bin_dir.join(".sentinel.tmp-0"), b"other-pid").unwrap();
    install(&paths, &ok_system());
    let s = read_json(&settings_path(&paths));
    for event in settings::EVENTS {
        assert_eq!(sentinel_handlers(&s, event).len(), 1, "{event}");
    }
    let mut names: Vec<_> = std::fs::read_dir(paths.home.join(".local/bin"))
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    names.sort();
    assert_eq!(names, ["sentinel"]);
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn uninstall_removes_binary_after_unit() {
    let paths = home_with("un-bin", Some(EXISTING));
    install(&paths, &ok_system());
    let sys = FakeSystem {
        unit: Some(unit_path(&paths)),
        bin: Some(paths.bin_file()),
        ..ok_system()
    };
    installer::uninstall(&paths, &sys).unwrap();
    assert_eq!(
        sys.calls()[0],
        (args(&["disable", "--now", "sentinel.service"]), true)
    );
    assert!(sys.bin_at_calls()[0], "{:?}", sys.bin_at_calls());
    assert!(!paths.bin_file().exists());
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn uninstall_never_removes_binary_outside_local_bin() {
    let paths = home_with("un-keep", Some(EXISTING));
    let src = source_bin(&paths);
    let other = paths.home.join("other/sentinel");
    std::fs::create_dir_all(other.parent().unwrap()).unwrap();
    std::fs::write(&other, b"keep-me").unwrap();
    install(&paths, &ok_system());
    installer::uninstall(&paths, &ok_system()).unwrap();
    assert!(src.exists(), "{}", src.display());
    assert_eq!(std::fs::read(&other).unwrap(), b"keep-me");
    assert!(!paths.bin_file().exists());
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn uninstall_without_binary_succeeds() {
    let paths = home_with("un-none", Some(EXISTING));
    install(&paths, &ok_system());
    std::fs::remove_file(paths.bin_file()).unwrap();
    installer::uninstall(&paths, &ok_system()).unwrap();
    assert!(
        !settings_path(&paths).exists() || {
            let after = read_json(&settings_path(&paths));
            settings::EVENTS
                .iter()
                .all(|e| sentinel_handlers(&after, e).is_empty())
        }
    );
    assert!(!unit_path(&paths).exists());
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn uninstall_from_local_bin_removes_itself() {
    let paths = home_with("un-self", Some(EXISTING));
    install(&paths, &ok_system());
    let dest = paths.bin_file();
    std::fs::copy(env!("CARGO_BIN_EXE_sentinel"), &dest).unwrap();
    let empty_bin = paths.home.join("empty-bin");
    std::fs::create_dir_all(&empty_bin).unwrap();
    let out = Command::new(&dest)
        .arg("uninstall")
        .env_clear()
        .env("PATH", &empty_bin)
        .env("HOME", &paths.home)
        .output()
        .unwrap();
    assert!(out.status.success(), "{:?}", out.status);
    assert!(!dest.exists());
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn uninstall_warns_when_binary_removal_fails() {
    let paths = home_with("un-nowrite", Some(EXISTING));
    install(&paths, &ok_system());
    let dir = paths.home.join(".local/bin");
    let mut perms = std::fs::metadata(&dir).unwrap().permissions();
    perms.set_mode(0o555);
    std::fs::set_permissions(&dir, perms.clone()).unwrap();
    let report = installer::uninstall(&paths, &ok_system()).unwrap();
    assert!(
        report
            .warnings
            .iter()
            .any(|w| w.contains(&paths.bin_file().display().to_string())),
        "{:?}",
        report.warnings
    );
    assert!(!unit_path(&paths).exists());
    let s = read_json(&settings_path(&paths));
    for event in settings::EVENTS {
        assert!(sentinel_handlers(&s, event).is_empty(), "{event}");
    }
    perms.set_mode(0o755);
    std::fs::set_permissions(&dir, perms).unwrap();
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn install_failure_after_place_does_not_leave_new_binary() {
    let paths = home_with("restore-none", Some(EXISTING));
    std::fs::create_dir_all(paths.home.join(".local")).unwrap();
    std::fs::write(paths.home.join(".local/state"), b"not-a-dir").unwrap();
    let err = installer::install(
        &paths,
        &Config::default(),
        &source_bin(&paths),
        &ok_system(),
    )
    .unwrap_err();
    assert!(err.contains("state"), "{err}");
    assert!(!paths.bin_file().exists());
    assert_eq!(
        std::fs::read(settings_path(&paths)).unwrap(),
        EXISTING.as_bytes()
    );
    assert!(!unit_path(&paths).exists());
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn install_failure_after_place_restores_previous_binary() {
    let paths = home_with("restore-old", Some(EXISTING));
    let dest = paths.bin_file();
    std::fs::create_dir_all(dest.parent().unwrap()).unwrap();
    std::fs::write(&dest, b"old-bin").unwrap();
    std::fs::write(paths.home.join(".local/state"), b"not-a-dir").unwrap();
    installer::install(
        &paths,
        &Config::default(),
        &source_bin(&paths),
        &ok_system(),
    )
    .unwrap_err();
    assert_eq!(std::fs::read(&dest).unwrap(), b"old-bin");
    assert_eq!(
        std::fs::read(settings_path(&paths)).unwrap(),
        EXISTING.as_bytes()
    );
    assert!(!unit_path(&paths).exists());
    let _ = std::fs::remove_dir_all(&paths.home);
}

fn not_updated_warning(exe: &Path, installed: &Path) -> String {
    format!(
        "widget não atualizado: não há sentinel-widget ao lado de {}; mantido o instalado em {}",
        exe.display(),
        installed.display()
    )
}

fn widget_bin(paths: &Paths) -> PathBuf {
    paths.home.join(".local/bin/sentinel-widget")
}

/// A build directory holding `sentinel` and `sentinel-widget`, as the release package does.
fn source_with_widget(paths: &Paths, widget: &[u8]) -> PathBuf {
    let sentinel = source_bin(paths);
    std::fs::write(sentinel.with_file_name("sentinel-widget"), widget).unwrap();
    sentinel
}

fn install_from(paths: &Paths, exe: &Path, sys: &FakeSystem) -> installer::Report {
    installer::install(paths, &Config::default(), exe, sys).unwrap()
}

fn widget_warnings(report: &installer::Report) -> Vec<&String> {
    report
        .warnings
        .iter()
        .filter(|w| w.contains("widget"))
        .collect()
}

#[test]
fn install_copies_the_sibling_widget() {
    let paths = home_with("gui-copy", Some(EXISTING));
    let exe = source_with_widget(&paths, b"widget-v1");
    let report = install_from(&paths, &exe, &ok_system());
    let widget = widget_bin(&paths);
    assert_eq!(std::fs::read(&widget).unwrap(), b"widget-v1");
    let mode = std::fs::metadata(&widget).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o755);
    let desktop = std::fs::read_to_string(installer::autostart::desktop_file(&paths)).unwrap();
    assert!(desktop.contains(&format!("Exec={}\n", widget.display())));
    assert_eq!(widget_warnings(&report), Vec::<&String>::new());

    // An update replaces it and leaves no temporary behind.
    source_with_widget(&paths, b"widget-v2");
    install_from(&paths, &exe, &ok_system());
    assert_eq!(std::fs::read(&widget).unwrap(), b"widget-v2");
    let mut names: Vec<_> = std::fs::read_dir(paths.home.join(".local/bin"))
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    names.sort();
    assert_eq!(names, ["sentinel", "sentinel-widget"]);
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn install_keeps_the_installed_widget_and_says_so() {
    let paths = home_with("gui-keep", Some(EXISTING));
    let exe = source_with_widget(&paths, b"widget-v1");
    install_from(&paths, &exe, &ok_system());
    std::fs::remove_file(exe.with_file_name("sentinel-widget")).unwrap();

    let report = install_from(&paths, &exe, &ok_system());
    let widget = widget_bin(&paths);
    assert_eq!(std::fs::read(&widget).unwrap(), b"widget-v1");
    assert!(installer::autostart::desktop_file(&paths).is_file());
    assert_eq!(
        widget_warnings(&report),
        [&not_updated_warning(&exe, &widget)]
    );

    // Running the installed binary itself is not an update: nothing to say about the widget.
    let report = install_from(&paths, &paths.bin_file(), &ok_system());
    assert_eq!(widget_warnings(&report), Vec::<&String>::new());
    assert_eq!(std::fs::read(&widget).unwrap(), b"widget-v1");
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn install_without_any_widget_warns_and_succeeds() {
    let paths = home_with("gui-none", Some(EXISTING));
    let report = install(&paths, &ok_system());
    assert_eq!(
        widget_warnings(&report),
        ["widget não encontrado, autostart não criado"]
    );
    assert!(!widget_bin(&paths).exists());
    assert!(!installer::autostart::desktop_file(&paths).exists());
    assert!(paths.bin_file().is_file());
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn failed_widget_copy_changes_nothing() {
    let paths = home_with("gui-fail", Some(EXISTING));
    std::fs::create_dir_all(paths.home.join(".local/bin")).unwrap();
    std::fs::write(paths.bin_file(), b"old-sentinel").unwrap();
    // A non-empty directory where the widget goes: the copy cannot replace it.
    std::fs::create_dir_all(widget_bin(&paths).join("in-the-way")).unwrap();
    let exe = source_with_widget(&paths, b"widget-v1");
    let sys = ok_system();

    let error = installer::install(&paths, &Config::default(), &exe, &sys).unwrap_err();
    assert!(
        error.contains(&widget_bin(&paths).display().to_string()),
        "{error}"
    );
    assert_eq!(std::fs::read(paths.bin_file()).unwrap(), b"old-sentinel");
    assert_eq!(
        std::fs::read(settings_path(&paths)).unwrap(),
        EXISTING.as_bytes()
    );
    assert!(!unit_path(&paths).exists());
    assert!(sys.calls().is_empty());
    let mut names: Vec<_> = std::fs::read_dir(paths.home.join(".local/bin"))
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    names.sort();
    assert_eq!(names, ["sentinel", "sentinel-widget"]);
    let _ = std::fs::remove_dir_all(&paths.home);
}

fn without_gtk() -> FakeSystem {
    FakeSystem {
        widget_errors: vec!["libgtk-4.so.1".into(), "libadwaita-1.so.0".into()],
        ..ok_system()
    }
}

#[test]
fn unloadable_widget_is_skipped_and_install_succeeds() {
    let paths = home_with("gui-unloadable", Some(EXISTING));
    let exe = source_with_widget(&paths, b"widget-v1");
    let sys = without_gtk();
    install_from(&paths, &exe, &sys);
    assert!(!widget_bin(&paths).exists());
    assert!(!installer::autostart::desktop_file(&paths).exists());
    assert!(icon_paths(&paths).iter().all(|path| !path.exists()));
    // The rest of the install is complete.
    assert!(paths.bin_file().is_file());
    assert!(unit_path(&paths).is_file());
    let settings_now = read_json(&settings_path(&paths));
    for event in settings::EVENTS {
        assert_eq!(sentinel_handlers(&settings_now, event).len(), 1, "{event}");
    }
    assert_eq!(sys.calls().len(), 3);
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn unloadable_widget_warning_names_libraries_and_versions() {
    let paths = home_with("gui-warning", Some(EXISTING));
    let exe = source_with_widget(&paths, b"widget-v1");
    let report = install_from(&paths, &exe, &without_gtk());
    let warnings = widget_warnings(&report);
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    for part in [
        "libgtk-4.so.1",
        "libadwaita-1.so.0",
        "GTK 4.8",
        "libadwaita 1.2",
        "não foi instalado",
    ] {
        assert!(warnings[0].contains(part), "{part}: {}", warnings[0]);
    }
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn unloadable_widget_removes_the_old_one() {
    let paths = home_with("gui-old", Some(EXISTING));
    let exe = source_with_widget(&paths, b"widget-v1");
    install_from(&paths, &exe, &ok_system());
    assert!(installer::autostart::desktop_file(&paths).is_file());

    source_with_widget(&paths, b"widget-v2");
    let report = install_from(&paths, &exe, &without_gtk());
    assert!(!widget_bin(&paths).exists());
    assert!(!installer::autostart::desktop_file(&paths).exists());
    let removed = format!(
        "o widget anterior em {} e o autostart foram removidos",
        widget_bin(&paths).display()
    );
    assert!(report.warnings.contains(&removed), "{:?}", report.warnings);
    let _ = std::fs::remove_dir_all(&paths.home);
}

/// Every file under `root`, relative to it.
fn files_under(root: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                pending.push(path);
            } else {
                let relative = path.strip_prefix(root).unwrap();
                found.push(relative.to_string_lossy().into_owned());
            }
        }
    }
    found.sort();
    found
}

#[test]
fn uninstall_removes_both_binaries_and_restores_settings() {
    let paths = home_with("gui-uninstall", Some(EXISTING));
    let exe = source_with_widget(&paths, b"widget-v1");
    install_from(&paths, &exe, &ok_system());
    installer::uninstall(&paths, &ok_system()).unwrap();
    assert!(!paths.bin_file().exists());
    assert!(!widget_bin(&paths).exists());
    assert!(!unit_path(&paths).exists());
    assert!(!installer::autostart::desktop_file(&paths).exists());
    assert!(icon_paths(&paths).iter().all(|path| !path.exists()));
    assert_eq!(
        read_json(&settings_path(&paths)),
        serde_json::from_str::<Value>(EXISTING).unwrap()
    );
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn uninstall_keeps_binaries_outside_local_bin() {
    let paths = home_with("gui-outside", Some(EXISTING));
    let exe = source_with_widget(&paths, b"widget-v1");
    install_from(&paths, &exe, &ok_system());
    installer::uninstall(&paths, &ok_system()).unwrap();
    assert_eq!(std::fs::read(&exe).unwrap(), b"sentinel-src-bin");
    assert_eq!(
        std::fs::read(exe.with_file_name("sentinel-widget")).unwrap(),
        b"widget-v1"
    );
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn uninstall_leaves_only_config_state_and_backups() {
    let paths = home_with("gui-leftovers", Some(EXISTING));
    let exe = source_with_widget(&paths, b"widget-v1");
    let before = files_under(&paths.home);
    install_from(&paths, &exe, &ok_system());
    installer::uninstall(&paths, &ok_system()).unwrap();
    let new: Vec<_> = files_under(&paths.home)
        .into_iter()
        .filter(|file| !before.contains(file))
        .collect();
    assert!(!new.is_empty(), "the backup and the token should remain");
    for file in &new {
        assert!(
            file.starts_with(".config/sentinel/")
                || file.starts_with(".local/state/sentinel/")
                || file.starts_with(".claude/settings.json.sentinel-bak-"),
            "left behind: {file}"
        );
    }
    let _ = std::fs::remove_dir_all(&paths.home);
}

fn call(what: &'static str, paths: &Paths, content: &[u8]) -> WidgetCall {
    (what, widget_bin(paths), Some(content.to_vec()))
}

/// Waits up to five seconds for `done`.
fn eventually(mut done: impl FnMut() -> bool) -> bool {
    let start = std::time::Instant::now();
    while start.elapsed() < std::time::Duration::from_secs(5) {
        if done() {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    done()
}

/// `Command::spawn` retried while the executable is busy (`ETXTBSY`).
/// Another test thread may fork between our write of a fixture executable and
/// our spawn; the child inherits the write fd until it execs (`CLOEXEC` only
/// closes it at exec), and `execve` refuses the file meanwhile. Retried only
/// for that errno, within a time budget so a real error still fails the test.
fn spawn_retrying(command: &mut Command) -> std::io::Result<std::process::Child> {
    const BUDGET: std::time::Duration = std::time::Duration::from_secs(2);
    let started = std::time::Instant::now();
    loop {
        match command.spawn() {
            Err(e)
                if e.kind() == std::io::ErrorKind::ExecutableFileBusy
                    && started.elapsed() < BUDGET =>
            {
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            other => return other,
        }
    }
}

#[test]
fn install_starts_the_widget_in_a_graphical_session() {
    let paths = home_with("gui-start", Some(EXISTING));
    let exe = source_with_widget(&paths, b"widget-v1");
    let sys = ok_system();
    let report = install_from(&paths, &exe, &sys);
    assert_eq!(
        sys.widget_calls(),
        [
            call("stop-any", &paths, b"widget-v1"),
            call("start", &paths, b"widget-v1")
        ]
    );
    assert_eq!(report.widget_started, Some(widget_bin(&paths)));

    // The real start runs the program, detached from this process group.
    let marker = paths.home.join("started");
    let program = paths.home.join("program");
    std::fs::write(
        &program,
        format!(
            "#!/bin/sh\ncut -d' ' -f1,5,6 /proc/$$/stat > \"{}\"\n",
            marker.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    widget::start(&program).unwrap();
    assert!(eventually(
        || std::fs::read_to_string(&marker).is_ok_and(|s| s.ends_with('\n'))
    ));
    let ids = std::fs::read_to_string(&marker).unwrap();
    let ids: Vec<_> = ids.split_whitespace().collect();
    assert_eq!(ids.len(), 3, "{ids:?}");
    assert_eq!(ids[0], ids[1], "the widget must lead its own process group");
    assert_eq!(
        ids[0], ids[2],
        "the widget must leave the terminal's session"
    );
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn update_restarts_the_running_widget() {
    let paths = home_with("gui-restart", Some(EXISTING));
    let exe = source_with_widget(&paths, b"widget-v1");
    install_from(&paths, &exe, &ok_system());
    source_with_widget(&paths, b"widget-v2");
    let sys = ok_system();
    install_from(&paths, &exe, &sys);
    // The old process is stopped before the new binary is started.
    assert_eq!(
        sys.widget_calls(),
        [
            call("stop-any", &paths, b"widget-v2"),
            call("start", &paths, b"widget-v2")
        ]
    );
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn uninstall_stops_only_the_installed_widget() {
    let paths = home_with("gui-stop", Some(EXISTING));
    let exe = source_with_widget(&paths, b"widget-v1");
    install_from(&paths, &exe, &ok_system());
    let sys = ok_system();
    installer::uninstall(&paths, &sys).unwrap();
    // Stopped while the binary was still there.
    assert_eq!(sys.widget_calls(), [call("stop", &paths, b"widget-v1")]);

    // With real processes: only the one running the installed path dies.
    let installed = widget_bin(&paths);
    let elsewhere = paths.home.join("build/other/sentinel-widget");
    std::fs::create_dir_all(elsewhere.parent().unwrap()).unwrap();
    let spawn = |path: &Path| {
        std::fs::copy("/bin/sleep", path).unwrap();
        spawn_retrying(Command::new(path).arg("60")).unwrap()
    };
    let mut ours = spawn(&installed);
    let mut theirs = spawn(&elsewhere);
    // An update replaces the file under the running process.
    std::fs::remove_file(&installed).unwrap();
    std::fs::write(&installed, b"new-version").unwrap();
    widget::stop(&installed).unwrap();
    assert!(eventually(|| ours.try_wait().unwrap().is_some()));
    assert!(theirs.try_wait().unwrap().is_none());
    theirs.kill().unwrap();
    theirs.wait().unwrap();

    // Another user's process on the same path is left alone.
    let proc_root = paths.home.join("proc");
    std::fs::create_dir_all(proc_root.join("42")).unwrap();
    std::os::unix::fs::symlink(&installed, proc_root.join("42/exe")).unwrap();
    let uid = std::fs::metadata(&proc_root).unwrap().uid();
    assert_eq!(widget::running(&proc_root, uid, &installed), [42]);
    assert_eq!(
        widget::running(&proc_root, uid + 1, &installed),
        Vec::<u32>::new()
    );
    let _ = std::fs::remove_dir_all(&paths.home);
}

/// The ETXTBSY flake made deterministic: `execve` refuses a file that is open
/// for writing. A sibling test thread's fork inherits the write fd of a fixture
/// just written (it closes at exec), so the spawn gets `ExecutableFileBusy`
/// until the holder closes it; the retry must wait it out.
#[test]
fn spawn_retrying_waits_while_the_executable_is_being_written() {
    use std::io::Write;
    let paths = home_with("spawn-etxtbsy", None);
    let exe = paths.home.join("sleepy");
    std::fs::copy("/bin/sleep", &exe).unwrap();
    let (opened, open_now) = std::sync::mpsc::channel();
    let writer = exe.clone();
    let holder = std::thread::spawn(move || {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .open(&writer)
            .unwrap();
        let _ = file.write_all(b"");
        opened.send(()).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(150));
        drop(file);
    });
    open_now.recv().unwrap();
    let mut command = Command::new(&exe);
    command.arg("60");
    let mut child =
        spawn_retrying(&mut command).expect("the retry must outlast a transient ETXTBSY");
    assert!(child.try_wait().unwrap().is_none());
    child.kill().unwrap();
    child.wait().unwrap();
    holder.join().unwrap();
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn without_a_display_the_widget_waits_for_next_login() {
    let paths = home_with("gui-ssh", Some(EXISTING));
    let exe = source_with_widget(&paths, b"widget-v1");
    let sys = FakeSystem {
        display: false,
        ..ok_system()
    };
    let report = install_from(&paths, &exe, &sys);
    assert_eq!(sys.widget_calls(), []);
    assert_eq!(report.widget_started, None);
    assert_eq!(
        widget_warnings(&report),
        ["sem sessão gráfica: o widget sobe no próximo login"]
    );
    // It is installed and set to start at login all the same.
    assert!(widget_bin(&paths).is_file());
    assert!(installer::autostart::desktop_file(&paths).is_file());

    // Nothing to start or to say when there is no widget.
    std::fs::remove_file(widget_bin(&paths)).unwrap();
    std::fs::remove_file(exe.with_file_name("sentinel-widget")).unwrap();
    let sys = ok_system();
    install_from(&paths, &exe, &sys);
    assert_eq!(sys.widget_calls(), []);
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn update_stops_every_sentinel_widget_of_the_user() {
    let paths = home_with("gui-any", Some(EXISTING));
    let proc_root = paths.home.join("proc");
    // A development install runs from `target/`, a replaced one reads "(deleted)".
    for (pid, exe) in [
        (10, "/home/dev/sentinel/target/release/sentinel-widget"),
        (11, "/home/dev/.local/bin/sentinel-widget"),
        (12, "/opt/old/sentinel-widget (deleted)"),
        (13, "/home/dev/.local/bin/sentinel"),
        (14, "/usr/bin/sentinel-widget-helper"),
        (15, "/usr/bin/other (deleted)"),
    ] {
        std::fs::create_dir_all(proc_root.join(pid.to_string())).unwrap();
        std::os::unix::fs::symlink(exe, proc_root.join(format!("{pid}/exe"))).unwrap();
    }
    let uid = std::fs::metadata(&proc_root).unwrap().uid();
    let mut found = widget::running_any(&proc_root, uid);
    found.sort_unstable();
    assert_eq!(found, [10, 11, 12]);
    assert_eq!(widget::running_any(&proc_root, uid + 1), Vec::<u32>::new());
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn install_without_a_new_widget_leaves_the_running_one() {
    let paths = home_with("gui-same", Some(EXISTING));
    let exe = source_with_widget(&paths, b"widget-v1");
    install_from(&paths, &exe, &ok_system());
    std::fs::remove_file(exe.with_file_name("sentinel-widget")).unwrap();
    // Neither a source without a widget nor the installed binary itself updates it.
    for source in [exe.clone(), paths.bin_file()] {
        let running = FakeSystem {
            widget_running: true,
            ..ok_system()
        };
        let report = install_from(&paths, &source, &running);
        assert_eq!(running.widget_calls(), [], "{source:?}");
        assert_eq!(report.widget_started, None);

        // Not running: it is opened, with nothing to stop.
        let stopped = ok_system();
        let report = install_from(&paths, &source, &stopped);
        assert_eq!(
            stopped.widget_calls(),
            [call("start", &paths, b"widget-v1")],
            "{source:?}"
        );
        assert_eq!(report.widget_started, Some(widget_bin(&paths)));
    }
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn widget_stop_or_start_failure_warns_and_install_succeeds() {
    for (failing, reason) in [("stop", "não encerrou"), ("start", "não abriu")] {
        let paths = home_with(&format!("gui-err-{failing}"), Some(EXISTING));
        let exe = source_with_widget(&paths, b"widget-v1");
        let sys = FakeSystem {
            widget_fails: Some(failing),
            ..ok_system()
        };
        let report = install_from(&paths, &exe, &sys);
        assert_eq!(report.widget_started, None, "{failing}");
        assert_eq!(
            widget_warnings(&report),
            [&format!(
                "widget não aberto ({reason}); ele sobe no próximo login"
            )]
        );
        assert!(widget_bin(&paths).is_file());
        assert!(installer::autostart::desktop_file(&paths).is_file());
        let _ = std::fs::remove_dir_all(&paths.home);
    }

    // A stop that fails while dropping a widget the host cannot load: said, and removed anyway.
    let paths = home_with("gui-err-unload", Some(EXISTING));
    let exe = source_with_widget(&paths, b"widget-v1");
    install_from(&paths, &exe, &ok_system());
    let sys = FakeSystem {
        widget_fails: Some("stop"),
        ..without_gtk()
    };
    let report = install_from(&paths, &exe, &sys);
    assert!(
        report
            .warnings
            .contains(&"widget não encerrado: não encerrou".to_string()),
        "{:?}",
        report.warnings
    );
    assert!(!widget_bin(&paths).exists());
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn a_graphical_session_is_display_or_wayland_display_not_empty() {
    use std::ffi::OsString;
    let env = |pairs: &'static [(&'static str, &'static str)]| {
        move |name: &str| {
            pairs
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| OsString::from(value))
        }
    };
    assert!(installer::display_in(env(&[("DISPLAY", ":0")])));
    assert!(installer::display_in(env(&[(
        "WAYLAND_DISPLAY",
        "wayland-0"
    )])));
    assert!(installer::display_in(env(&[
        ("DISPLAY", ""),
        ("WAYLAND_DISPLAY", "wayland-0")
    ])));
    assert!(!installer::display_in(env(&[])));
    assert!(!installer::display_in(env(&[("DISPLAY", "")])));
    assert!(!installer::display_in(env(&[
        ("DISPLAY", ""),
        ("WAYLAND_DISPLAY", "")
    ])));
    assert!(!installer::display_in(env(&[("OTHER", ":0")])));
}

#[test]
fn embedded_icons_are_the_designed_files() {
    // The copies the binaries embed are the files in docs/assets; dev/icons.sh --check covers the PNGs.
    let embedded: [(&[u8], &[u8]); 3] = [
        (
            include_bytes!("../widget/assets/sentinel.svg"),
            include_bytes!("../docs/assets/icone-sentinel.svg"),
        ),
        (
            include_bytes!("../widget/assets/sentinel-small.svg"),
            include_bytes!("../docs/assets/icone-sentinel-pequeno.svg"),
        ),
        (
            include_bytes!("../widget/assets/sentinel-128.png"),
            include_bytes!("../docs/assets/icone-sentinel-128.png"),
        ),
    ];
    for (copy, source) in embedded {
        assert_eq!(copy, source);
    }
    // GTK paints every path of a symbolic icon, so it can have no stroke to lose.
    let symbolic = include_str!("../widget/assets/sentinel-symbolic.svg");
    assert!(!symbolic.contains("stroke"));
}
