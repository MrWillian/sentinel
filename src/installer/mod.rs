//! `sentinel install` / `uninstall` (design: installer).

pub mod agents;
pub mod autostart;
pub mod binary;
pub mod settings;
pub mod systemd;
pub mod widget;

use crate::agent::Agent;
use crate::config::{Config, Paths};
use crate::token;
use serde_json::{json, Value};
use std::ffi::{OsStr, OsString};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Lowest Claude Code version tested with Sentinel (RNF-09).
pub const MIN_CLAUDE_VERSION: (u64, u64, u64) = (2, 1, 326);

/// Whether `var` (the environment, or a stand-in) names a graphical session: `DISPLAY` or
/// `WAYLAND_DISPLAY`, set and not empty.
pub fn display_in(var: impl Fn(&str) -> Option<OsString>) -> bool {
    ["DISPLAY", "WAYLAND_DISPLAY"]
        .iter()
        .any(|name| var(name).is_some_and(|value| !value.is_empty()))
}

/// Which widget processes of this user to end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stop {
    /// Those running the installed binary: uninstall ends only what it installed.
    Installed,
    /// Any `sentinel-widget`, wherever it runs from: the widget is single-instance, so a
    /// development build left running would keep the new one from opening.
    Any,
}

/// What the installer needs from the machine; tests pass a fake.
pub trait System {
    /// Output of `claude --version`, `None` when it cannot run.
    fn claude_version(&self) -> Option<String>;
    /// Runs `systemctl --user <args>`.
    fn systemctl(&self, args: &[&str]) -> Result<(), String>;
    /// Whether `sentinel.service` is active (`systemctl --user is-active`).
    fn daemon_active(&self) -> bool;
    /// Whether `sentinel.service` is enabled (`systemctl --user is-enabled`).
    fn daemon_enabled(&self) -> bool;
    /// Rebuilds the icon cache of `theme_dir`; `Ok` when the host has no tool for it.
    fn update_icon_cache(&self, theme_dir: &Path) -> Result<(), String>;
    /// The process `PATH`, used to warn when `~/.local/bin` is missing from it.
    fn path_var(&self) -> Option<OsString>;
    /// `GROK_HOME`, where Grok keeps its folder instead of `~/.grok`.
    fn grok_home(&self) -> Option<PathBuf> {
        None
    }
    /// What keeps the `sentinel-widget` at `path` from loading; empty when it loads.
    fn widget_load_errors(&self, path: &Path) -> Vec<String>;
    /// Whether there is a graphical session to open the widget in.
    fn has_display(&self) -> bool;
    /// Whether any `sentinel-widget` of this user is running.
    fn widget_running(&self) -> bool;
    /// Ends widget processes and waits for them to exit; `path` is the installed widget.
    fn stop_widget(&self, path: &Path, which: Stop) -> Result<(), String>;
    /// Starts the widget at `path`, detached from the terminal.
    fn start_widget(&self, path: &Path) -> Result<(), String>;
}

/// The real machine: runs `claude` and `systemctl` from `PATH`.
pub struct RealSystem;

/// Whether `program` runs and exits with 0; its output is discarded.
fn exits_zero(program: &str, args: &[&str]) -> bool {
    Command::new(program)
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

/// Runs the icon cache tool over `theme_dir`; a host without it is not an error.
fn run_icon_cache_tool(program: &str, theme_dir: &Path) -> Result<(), String> {
    let status = Command::new(program)
        // A user's hicolor directory usually has no `index.theme` of its own.
        .args(["--force", "--ignore-theme-index", "--quiet"])
        .arg(theme_dir)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
    match status {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err(format!("{program} saiu com {status}")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

impl System for RealSystem {
    fn claude_version(&self) -> Option<String> {
        let out = Command::new("claude").arg("--version").output().ok()?;
        out.status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
    }

    fn systemctl(&self, args: &[&str]) -> Result<(), String> {
        let status = Command::new("systemctl")
            .arg("--user")
            .args(args)
            .status()
            .map_err(|e| e.to_string())?;
        if status.success() {
            Ok(())
        } else {
            Err(format!(
                "systemctl --user {} saiu com {status}",
                args.join(" ")
            ))
        }
    }

    fn daemon_active(&self) -> bool {
        exits_zero("systemctl", &["--user", "is-active", systemd::UNIT])
    }

    fn daemon_enabled(&self) -> bool {
        exits_zero("systemctl", &["--user", "is-enabled", systemd::UNIT])
    }

    fn update_icon_cache(&self, theme_dir: &Path) -> Result<(), String> {
        run_icon_cache_tool("gtk-update-icon-cache", theme_dir)
    }

    fn path_var(&self) -> Option<OsString> {
        std::env::var_os("PATH")
    }

    fn grok_home(&self) -> Option<PathBuf> {
        std::env::var_os("GROK_HOME").map(PathBuf::from)
    }

    fn widget_load_errors(&self, path: &Path) -> Vec<String> {
        widget::load_errors(path)
    }

    fn has_display(&self) -> bool {
        display_in(|name| std::env::var_os(name))
    }

    fn widget_running(&self) -> bool {
        widget::any_running()
    }

    fn stop_widget(&self, path: &Path, which: Stop) -> Result<(), String> {
        match which {
            Stop::Installed => widget::stop(path),
            Stop::Any => widget::stop_any(),
        }
    }

    fn start_widget(&self, path: &Path) -> Result<(), String> {
        widget::start(path)
    }
}

/// What install/uninstall did, for the terminal.
#[derive(Debug, Default)]
pub struct Report {
    pub settings: PathBuf,
    pub backup: Option<PathBuf>,
    pub warnings: Vec<String>,
    pub binary: Option<PathBuf>,
    /// The widget this run opened.
    pub widget_started: Option<PathBuf>,
    /// Per-agent summary lines printed after install.
    pub summary: Vec<String>,
}

pub fn settings_file(paths: &Paths) -> PathBuf {
    paths.home.join(".claude/settings.json")
}

/// Where install records what uninstall must put back.
pub(crate) fn install_record(paths: &Paths) -> PathBuf {
    paths.state_dir.join("install.json")
}

/// Adds the Sentinel hooks to `~/.claude/settings.json` (RF-05). An invalid
/// settings file is an error and nothing is written.
pub fn install(
    paths: &Paths,
    cfg: &Config,
    exe: &Path,
    sys: &dyn System,
) -> Result<Report, String> {
    install_with_choice(paths, cfg, exe, sys, &agents::Choice::default())
}

/// `install` with the flags of this run; the saved choice is always reapplied.
pub fn install_with_choice(
    paths: &Paths,
    cfg: &Config,
    exe: &Path,
    sys: &dyn System,
    requested: &agents::Choice,
) -> Result<Report, String> {
    if requested.skip.contains(&Agent::Claude) {
        return Err("--skip-agent claude não é permitido: o Claude é o produto base".into());
    }
    let record_file = install_record(paths);
    let mut record: Value = std::fs::read_to_string(&record_file)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_else(|| json!({}));
    let saved = agents::Choice::from_record(&record);
    let choice = merge_choice(&saved, requested)?;
    let file = settings_file(paths);
    let existing = read_settings(&file)?;
    if let Some((value, _)) = &existing {
        check_hooks_shape(&file, value)?;
    }
    let dest = paths.bin_file();
    let widget = widget_file(paths);
    let source = exe.with_file_name("sentinel-widget");
    let unloadable = if source.is_file() {
        sys.widget_load_errors(&source)
    } else {
        Vec::new()
    };
    // Asked before anything is copied: afterwards the destination exists either way.
    let updating_from_elsewhere = !binary::same_file(exe, &dest);
    let new_widget = source.is_file() && !binary::same_file(&source, &widget);

    let mut placed = vec![binary::Placed::new(exe, &dest, ".sentinel.prev")?];
    if source.is_file() && unloadable.is_empty() {
        match binary::Placed::new(&source, &widget, ".sentinel-widget.prev") {
            Ok(p) => placed.push(p),
            Err(e) => {
                placed.iter().for_each(binary::Placed::restore);
                return Err(e);
            }
        }
    }

    match write_hooks(paths, cfg, sys, &file, &dest, existing, &mut record) {
        Ok(mut report) => {
            placed.iter().for_each(binary::Placed::keep);
            report.warnings.extend(systemd::install(paths, &dest, sys)?);
            if unloadable.is_empty() {
                report
                    .warnings
                    .extend(autostart::install(paths, &dest, sys)?);
                open_widget(&widget, new_widget, sys, &mut report);
            } else {
                report.warnings.extend(skip_widget(paths, sys, &unloadable));
            }
            if !source.is_file() && updating_from_elsewhere && widget.is_file() {
                report.warnings.push(format!(
                    "widget não atualizado: não há sentinel-widget ao lado de {}; mantido o instalado em {}",
                    exe.display(),
                    widget.display()
                ));
            }
            integrate_agents(paths, &dest, sys, &choice, &mut record, &mut report)?;
            Ok(report)
        }
        Err(e) => {
            placed.iter().for_each(binary::Placed::restore);
            Err(e)
        }
    }
}

fn merge_choice(
    saved: &agents::Choice,
    requested: &agents::Choice,
) -> Result<agents::Choice, String> {
    if saved.skip.contains(&Agent::Claude) || requested.skip.contains(&Agent::Claude) {
        return Err("--skip-agent claude não é permitido: o Claude é o produto base".into());
    }
    let mut include = saved.include.clone();
    let mut skip = saved.skip.clone();
    for agent in &requested.include {
        if !include.contains(agent) {
            include.push(*agent);
        }
        skip.retain(|skipped| skipped != agent);
    }
    for agent in &requested.skip {
        if *agent == Agent::Claude {
            return Err("--skip-agent claude não é permitido: o Claude é o produto base".into());
        }
        include.retain(|included| included != agent);
        if !skip.contains(agent) {
            skip.push(*agent);
        }
    }
    Ok(agents::Choice { include, skip })
}

fn integrate_agents(
    paths: &Paths,
    dest: &Path,
    sys: &dyn System,
    choice: &agents::Choice,
    record: &mut Value,
    report: &mut Report,
) -> Result<(), String> {
    let path_var = sys.path_var();
    let mut detected = vec![Agent::Claude];
    detected.extend(agents::detect(
        paths,
        path_var.as_deref(),
        sys.grok_home().as_deref(),
    ));
    let applied = agents::resolve(&detected, choice);
    let mut integrated = record
        .get("agents")
        .and_then(|agents| agents.get("integrated"))
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    for agent in Agent::ALL {
        let name = agent.wire();
        if applied.contains(&agent) {
            match agent {
                Agent::Claude => {
                    integrated.insert(
                        name.to_string(),
                        json!({ "file": settings_file(paths).display().to_string() }),
                    );
                    report.summary.push(format!(
                        "Claude: hooks em {}; o uninstall remove os hooks do Sentinel",
                        settings_file(paths).display()
                    ));
                }
                Agent::Cursor => match agents::cursor::install(paths, dest) {
                    Ok(meta) => {
                        let old = integrated.get(name);
                        integrated.insert(name.to_string(), merge_cursor_meta(old, meta));
                        report.summary.push(format!(
                            "Cursor: hooks beforeSubmitPrompt e stop em {}; o uninstall remove só as entradas do Sentinel",
                            agents::cursor::hooks_file(paths).display()
                        ));
                    }
                    Err(e) => {
                        report.warnings.push(format!("Cursor: {e}"));
                    }
                },
                Agent::Grok => integrate_grok(paths, dest, sys, &mut integrated, report),
                Agent::Opencode => match agents::opencode::install(paths) {
                    Ok((meta, warning)) => {
                        report
                            .warnings
                            .extend(warning.map(|w| format!("opencode: {w}")));
                        if let Some(meta) = meta {
                            integrated.insert(name.to_string(), meta);
                            report.summary.push(format!(
                                "opencode: plugin em {}; o uninstall remove o plugin do Sentinel",
                                agents::opencode::plugin_file(paths).display()
                            ));
                        } else {
                            integrated.remove(name);
                        }
                    }
                    Err(e) => {
                        report.warnings.push(format!("opencode: {e}"));
                    }
                },
            }
        } else if choice.skip.contains(&agent) {
            let old = integrated.get(name).cloned();
            let removed = match agent {
                Agent::Cursor => agents::cursor::uninstall(paths, old.as_ref()),
                Agent::Opencode => agents::opencode::uninstall(paths).map(|warning| {
                    report
                        .warnings
                        .extend(warning.map(|w| format!("opencode: {w}")));
                }),
                Agent::Grok => {
                    let file = agents::grok::recorded_file(
                        paths,
                        old.as_ref(),
                        sys.grok_home().as_deref(),
                    );
                    agents::grok::uninstall(&file).map(|warning| {
                        report
                            .warnings
                            .extend(warning.map(|w| format!("Grok: {w}")));
                    })
                }
                Agent::Claude => Ok(()),
            };
            match removed {
                Ok(()) => {
                    integrated.remove(name);
                }
                Err(e) => {
                    report.warnings.push(format!("{}: {e}", agent.label()));
                    // The Grok record keeps the folder `uninstall` has to go back to.
                    if agent != Agent::Grok {
                        integrated.remove(name);
                    }
                }
            }
        }
    }
    // Entries of an earlier install on a machine where only Grok is left: they
    // stay, as Grok is no reason to change that file, and Grok reads it too.
    if applied.contains(&Agent::Grok)
        && !applied.contains(&Agent::Cursor)
        && agents::cursor::has_sentinel_hooks(paths)
    {
        report.warnings.push(format!(
            "Cursor antigo não detectado, mas as entradas do Sentinel continuam em {} e o Grok pode citá-las como erro; para removê-las rode `sentinel install --skip-agent cursor`",
            agents::cursor::hooks_file(paths).display()
        ));
    }
    agents::write_record(record, choice, Value::Object(integrated));
    std::fs::write(install_record(paths), record.to_string()).map_err(|e| {
        format!(
            "não foi possível gravar {}: {e}",
            install_record(paths).display()
        )
    })
}

/// Writes the Grok hook file. One recorded in another folder (`GROK_HOME`
/// changed) is removed, so the turns are not reported twice.
fn integrate_grok(
    paths: &Paths,
    dest: &Path,
    sys: &dyn System,
    integrated: &mut serde_json::Map<String, Value>,
    report: &mut Report,
) {
    let name = Agent::Grok.wire();
    let file = agents::grok::hooks_file(paths, sys.grok_home().as_deref());
    let recorded = integrated
        .get(name)
        .and_then(|meta| meta.get("file"))
        .and_then(Value::as_str)
        .map(PathBuf::from)
        .filter(|recorded| recorded != &file);
    match agents::grok::install(&file, dest) {
        Ok((meta, warning)) => {
            report
                .warnings
                .extend(warning.map(|w| format!("Grok: {w}")));
            let Some(meta) = meta else {
                integrated.remove(name);
                return;
            };
            if let Some(recorded) = recorded {
                match agents::grok::uninstall(&recorded) {
                    Ok(warning) => report
                        .warnings
                        .extend(warning.map(|w| format!("Grok: {w}"))),
                    Err(e) => report.warnings.push(format!("Grok: {e}")),
                }
            }
            integrated.insert(name.to_string(), meta);
            report.summary.push(format!(
                "Grok: hooks em {}; o Grok só os roda em pasta confiável; o uninstall remove o arquivo do Sentinel",
                file.display()
            ));
        }
        Err(e) => report.warnings.push(format!("Grok: {e}")),
    }
}

fn merge_cursor_meta(old: Option<&Value>, new: Value) -> Value {
    let mut merged = new;
    let Some(old) = old else {
        return merged;
    };
    let was_created = old
        .get("created_file")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    if was_created {
        if let Some(obj) = merged.as_object_mut() {
            obj.insert("created_file".to_string(), json!(true));
        }
    }
    let mut events: Vec<String> = old
        .get("created_events")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    if let Some(current) = merged.get("created_events").and_then(Value::as_array) {
        for event in current.iter().filter_map(Value::as_str) {
            if !events.iter().any(|known| known == event) {
                events.push(event.to_string());
            }
        }
    }
    if let Some(obj) = merged.as_object_mut() {
        obj.insert("created_events".to_string(), json!(events));
    }
    merged
}

/// Opens the installed widget when there is a session for it. A `new` one replaces whatever
/// widget is running; otherwise a running one is left alone.
fn open_widget(widget: &Path, new: bool, sys: &dyn System, report: &mut Report) {
    if !widget.is_file() {
        return;
    }
    if !sys.has_display() {
        report
            .warnings
            .push("sem sessão gráfica: o widget sobe no próximo login".to_string());
        return;
    }
    if !new && sys.widget_running() {
        return;
    }
    let stopped = if new {
        sys.stop_widget(widget, Stop::Any)
    } else {
        Ok(())
    };
    match stopped.and_then(|()| sys.start_widget(widget)) {
        Ok(()) => report.widget_started = Some(widget.to_path_buf()),
        Err(e) => report.warnings.push(format!(
            "widget não aberto ({e}); ele sobe no próximo login"
        )),
    }
}

/// The new widget does not load: an older one would be left behind a newer daemon, so it goes too.
fn skip_widget(paths: &Paths, sys: &dyn System, errors: &[String]) -> Vec<String> {
    let mut warnings = vec![widget::unloadable_warning(errors)];
    let installed = widget_file(paths);
    if installed.is_file() {
        if let Err(e) = sys.stop_widget(&installed, Stop::Installed) {
            warnings.push(format!("widget não encerrado: {e}"));
        }
        match binary::remove(&installed) {
            Some(warning) => warnings.push(warning),
            None => warnings.push(format!(
                "o widget anterior em {} e o autostart foram removidos",
                installed.display()
            )),
        }
    }
    warnings.extend(autostart::uninstall(paths, sys));
    warnings
}

fn widget_file(paths: &Paths) -> PathBuf {
    paths.bin_file().with_file_name("sentinel-widget")
}

/// Settings, backup and install record. Runs after `place`; the caller restores the binary on `Err`.
#[allow(clippy::too_many_arguments)]
fn write_hooks(
    paths: &Paths,
    cfg: &Config,
    sys: &dyn System,
    file: &Path,
    dest: &Path,
    existing: Option<(Value, Vec<u8>)>,
    record: &mut Value,
) -> Result<Report, String> {
    let mut report = Report {
        settings: file.to_path_buf(),
        binary: Some(dest.to_path_buf()),
        ..Default::default()
    };
    if let Some(w) = version_warning(sys.claude_version().as_deref()) {
        report.warnings.push(w);
    }
    let local_bin = paths.home.join(".local/bin");
    if !path_has_dir(sys.path_var().as_deref(), &local_bin) {
        report
            .warnings
            .push(format!("{} não está no PATH", local_bin.display()));
    }
    let current = existing
        .as_ref()
        .map(|(v, _)| v.clone())
        .unwrap_or(json!({}));
    if has_other_permission_handler(&current) {
        report.warnings.push(
            "outro hook de PermissionRequest já está configurado; ele pode decidir antes do Sentinel"
                .to_string(),
        );
    }
    token::ensure(paths).map_err(|e| format!("não foi possível criar o token: {e}"))?;

    // Fresh install (none of our hooks yet): remember what uninstall must restore.
    if !record.is_object() {
        *record = json!({});
    }
    if settings::remove_hooks(current.clone()) == current {
        let root = record.as_object_mut().expect("object");
        root.insert("created_settings".into(), json!(existing.is_none()));
        root.insert(
            "empty_keys".into(),
            json!(settings::empty_hook_keys(&current)),
        );
    }
    paths
        .ensure_state_dir()
        .and_then(|_| std::fs::write(install_record(paths), record.to_string()))
        .map_err(|e| {
            format!(
                "não foi possível gravar {}: {e}",
                install_record(paths).display()
            )
        })?;

    if let Some((_, raw)) = &existing {
        report.backup = Some(write_backup(file, raw)?);
    }
    let updated = settings::add_hooks(current, dest, cfg.timeout_secs);
    write_atomic(file, &updated)?;
    Ok(report)
}

fn path_has_dir(path: Option<&OsStr>, dir: &Path) -> bool {
    path.is_some_and(|p| std::env::split_paths(p).any(|e| e == dir))
}

/// Removes the Sentinel hooks and puts back what install recorded (RF-09, RNF-08).
pub fn uninstall(paths: &Paths, sys: &dyn System) -> Result<Report, String> {
    let file = settings_file(paths);
    let mut report = Report {
        settings: file.clone(),
        ..Default::default()
    };
    let record: Value = std::fs::read_to_string(install_record(paths))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(json!({}));
    if let Some((current, _)) = read_settings(&file)? {
        let keys: Vec<String> = record["empty_keys"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|k| k.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default();
        let restored = settings::restore_empty_keys(settings::remove_hooks(current), &keys);
        if record["created_settings"] == true && restored == json!({}) {
            std::fs::remove_file(&file)
                .map_err(|e| format!("não foi possível remover {}: {e}", file.display()))?;
        } else {
            write_atomic(&file, &restored)?;
        }
    } else {
        report
            .warnings
            .push(format!("{} não existe", file.display()));
    }
    let cursor_record = record.pointer("/agents/integrated/cursor");
    if let Err(e) = agents::cursor::uninstall(paths, cursor_record) {
        report.warnings.push(format!("Cursor: {e}"));
    }
    match agents::opencode::uninstall(paths) {
        Ok(warning) => report
            .warnings
            .extend(warning.map(|w| format!("opencode: {w}"))),
        Err(e) => report.warnings.push(format!("opencode: {e}")),
    }
    let grok_file = agents::grok::recorded_file(
        paths,
        record.pointer("/agents/integrated/grok"),
        sys.grok_home().as_deref(),
    );
    match agents::grok::uninstall(&grok_file) {
        Ok(warning) => report
            .warnings
            .extend(warning.map(|w| format!("Grok: {w}"))),
        Err(e) => report.warnings.push(format!("Grok: {e}")),
    }
    let _ = std::fs::remove_file(install_record(paths));
    report.warnings.extend(systemd::uninstall(paths, sys));
    report.warnings.extend(autostart::uninstall(paths, sys));
    if let Err(e) = sys.stop_widget(&widget_file(paths), Stop::Installed) {
        report.warnings.push(format!("widget não encerrado: {e}"));
    }
    for installed in [paths.bin_file(), widget_file(paths)] {
        report.warnings.extend(binary::remove(&installed));
    }
    Ok(report)
}

/// Parsed settings and their raw bytes; `None` when the file does not exist.
fn read_settings(file: &Path) -> Result<Option<(Value, Vec<u8>)>, String> {
    let raw = match std::fs::read(file) {
        Ok(raw) => raw,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("não foi possível ler {}: {e}", file.display())),
    };
    let value: Value = serde_json::from_slice(&raw).map_err(|e| {
        format!(
            "{} não é JSON válido ({e}); nada foi alterado",
            file.display()
        )
    })?;
    if !value.is_object() {
        return Err(format!(
            "{} não contém um objeto JSON; nada foi alterado",
            file.display()
        ));
    }
    Ok(Some((value, raw)))
}

/// `hooks`, when present, must be an object whose values are lists; anything
/// else would be overwritten by install, so it is an error and nothing is written.
fn check_hooks_shape(file: &Path, settings: &Value) -> Result<(), String> {
    let Some(hooks) = settings.get("hooks") else {
        return Ok(());
    };
    let Some(events) = hooks.as_object() else {
        return Err(format!(
            "{}: \"hooks\" não é um objeto; nada foi alterado",
            file.display()
        ));
    };
    match events.iter().find(|(_, groups)| !groups.is_array()) {
        Some((event, _)) => Err(format!(
            "{}: \"hooks.{event}\" não é uma lista; nada foi alterado",
            file.display()
        )),
        None => Ok(()),
    }
}

/// Warning for a Claude Code older than 2.1.326 or a version we cannot read (RNF-09).
fn version_warning(output: Option<&str>) -> Option<String> {
    let (min_a, min_b, min_c) = MIN_CLAUDE_VERSION;
    let min = format!("{min_a}.{min_b}.{min_c}");
    let parsed = output.and_then(|o| {
        let v = o.split_whitespace().next()?;
        let mut n = v.split('.').map(|p| p.parse::<u64>().ok());
        let version = (n.next()??, n.next()??, n.next()??);
        n.next().is_none().then_some((v.to_string(), version))
    });
    match parsed {
        None => Some(format!(
            "versão do Claude Code não reconhecida ({}); testado com {min} ou mais nova",
            output.unwrap_or("claude --version falhou")
        )),
        Some((v, version)) if version < MIN_CLAUDE_VERSION => Some(format!(
            "Claude Code {v} é anterior a {min}, a versão testada; o Sentinel pode não funcionar"
        )),
        Some(_) => None,
    }
}

fn has_other_permission_handler(settings: &Value) -> bool {
    settings["hooks"]["PermissionRequest"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|g| g["hooks"].as_array())
        .flatten()
        .any(|h| !settings::is_ours(h))
}

/// Copies the original bytes to `settings.json.sentinel-bak-AAAAMMDD-HHMMSS`;
/// never overwrites an earlier backup.
pub(crate) fn write_backup(file: &Path, raw: &[u8]) -> Result<PathBuf, String> {
    let now = time::OffsetDateTime::now_local().unwrap_or_else(|_| time::OffsetDateTime::now_utc());
    let stamp = now
        .format(time::macros::format_description!(
            "[year][month][day]-[hour][minute][second]"
        ))
        .map_err(|e| e.to_string())?;
    let base = format!("{}.sentinel-bak-{stamp}", file.display());
    for n in 0.. {
        let path = PathBuf::from(if n == 0 {
            base.clone()
        } else {
            format!("{base}-{n}")
        });
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)
        {
            Ok(mut f) => {
                f.write_all(raw)
                    .map_err(|e| format!("não foi possível gravar {}: {e}", path.display()))?;
                return Ok(path);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("não foi possível gravar {}: {e}", path.display())),
        }
    }
    unreachable!()
}

/// Writes `value` with 2-space indentation via a temp file and rename, keeping the file mode.
fn write_atomic(file: &Path, value: &Value) -> Result<(), String> {
    let err = |e: std::io::Error| format!("não foi possível gravar {}: {e}", file.display());
    let dir = file.parent().expect("settings has a parent");
    std::fs::create_dir_all(dir).map_err(err)?;
    let tmp = dir.join(".settings.json.sentinel-tmp");
    let mut text = serde_json::to_string_pretty(value).expect("serializable");
    text.push('\n');
    std::fs::write(&tmp, text).map_err(err)?;
    if let Ok(meta) = std::fs::metadata(file) {
        std::fs::set_permissions(&tmp, meta.permissions()).map_err(err)?;
    }
    std::fs::rename(&tmp, file).map_err(err)
}

#[cfg(test)]
mod exits_zero_tests {
    use super::exits_zero;

    #[test]
    fn exits_zero_is_true_only_for_status_zero() {
        assert!(exits_zero("true", &[]));
        assert!(!exits_zero("false", &[]));
        assert!(!exits_zero("sentinel-no-such-program", &[]));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_icon_cache_tool_is_not_an_error() {
        let dir = std::env::temp_dir();
        assert_eq!(
            run_icon_cache_tool("sentinel-no-such-program", &dir),
            Ok(())
        );
        assert!(run_icon_cache_tool("false", &dir).is_err());
    }
}
