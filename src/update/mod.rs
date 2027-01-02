//! `sentinel update`: update and roll back from the published releases (AD-056).
//!
//! `run` takes everything by parameter (the base URL, the platform, the paths, the system, the
//! interrupt flag and both streams), so the tests reach every branch without the real network,
//! the real systemd or a graphical session.

pub mod fetch;
pub mod package;
pub mod release;
pub mod signals;

use crate::config::Paths;
use crate::installer::{systemd, Stop as WidgetStop, System};
use fetch::{FetchError, Scheme, Timeouts};
use release::{Entry, Version};
use std::cmp::Ordering;
use std::ffi::CString;
use std::fs::{self, File};
use std::io::Write;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::os::unix::io::AsRawFd;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering as Flag};

/// Largest `SHA256SUMS` accepted.
const SUMS_MAX_BYTES: u64 = 1024 * 1024;
/// Largest package accepted (the real one has about 15 MB).
const TARBALL_MAX_BYTES: u64 = 256 * 1024 * 1024;
/// The first release that has `sentinel update` (AD-046).
const FIRST_WITH_UPDATE: Version = Version(0, 4, 0);
/// The first release that integrates other agents (Cursor, opencode). Rolling
/// back below it removes those integrations before the old install runs.
const FIRST_WITH_AGENT_INTEGRATIONS: Version = Version(0, 5, 0);
/// The first release that integrates Grok Build. A threshold that is too high
/// only removes a file the destination's install writes again; one that is too
/// low leaves a hook that nothing removes.
const FIRST_WITH_GROK: Version = Version(0, 7, 0);

/// What the command line asked for.
#[derive(Debug, Clone, Default)]
pub struct Options {
    pub check: bool,
    pub version: Option<String>,
}

/// Everything `run` reads from the machine.
#[derive(Debug, Clone)]
pub struct Env {
    /// The releases base, without a trailing slash.
    pub base: String,
    /// `SENTINEL_INSECURE_TEST=1`: a plain-http base is allowed.
    pub insecure_http: bool,
    /// The version of the binary that runs the command.
    pub installed: Version,
    /// `(os, arch)` as in `std::env::consts`.
    pub platform: (String, String),
    pub timeouts: Timeouts,
    /// Where the `0700` working folder is made (`$TMPDIR`, or `/tmp`).
    pub tmp_dir: PathBuf,
}

impl Env {
    /// The real machine: `SENTINEL_RELEASE_BASE` and `SENTINEL_INSECURE_TEST=1` (the names the
    /// install script uses) move the releases for the tests; a user never sets them.
    pub fn from_process() -> Env {
        let base = std::env::var("SENTINEL_RELEASE_BASE")
            .ok()
            .filter(|base| !base.is_empty())
            .unwrap_or_else(|| crate::version::RELEASES_BASE.to_string());
        Env {
            base: base.trim_end_matches('/').to_string(),
            insecure_http: std::env::var("SENTINEL_INSECURE_TEST").is_ok_and(|v| v == "1"),
            installed: Version::parse(env!("CARGO_PKG_VERSION")).unwrap_or(Version(0, 0, 0)),
            platform: (
                std::env::consts::OS.to_string(),
                std::env::consts::ARCH.to_string(),
            ),
            timeouts: Timeouts::default(),
            tmp_dir: std::env::temp_dir(),
        }
    }
}

/// Why the flow stopped.
#[derive(Debug)]
enum Stop {
    Fail(String),
    Interrupted,
}

fn fail(message: impl Into<String>) -> Stop {
    Stop::Fail(message.into())
}

impl From<FetchError> for Stop {
    fn from(error: FetchError) -> Stop {
        match error {
            FetchError::Interrupted => Stop::Interrupted,
            other => Stop::Fail(other.to_string()),
        }
    }
}

/// Runs the command; the exit code is 0 when the question was answered or the release
/// installed, 1 on error and 130 when interrupted.
pub fn run(
    opts: &Options,
    env: &Env,
    paths: &Paths,
    sys: &dyn System,
    interrupted: &AtomicBool,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    match flow(opts, env, paths, sys, interrupted, out, err) {
        Ok(()) => 0,
        Err(Stop::Interrupted) => 130,
        Err(Stop::Fail(message)) => {
            let _ = writeln!(err, "sentinel update: {message}");
            1
        }
    }
}

fn flow(
    opts: &Options,
    env: &Env,
    paths: &Paths,
    sys: &dyn System,
    interrupted: &AtomicBool,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<(), Stop> {
    let wanted = match &opts.version {
        Some(text) => Some(Version::parse(text).map_err(|_| fail("versão inválida: use vX.Y.Z"))?),
        None => None,
    };
    if (env.platform.0.as_str(), env.platform.1.as_str()) != ("linux", "x86_64") {
        return Err(fail(format!(
            "sistema não suportado: {} {}. Há pacote só para Linux x86_64.",
            env.platform.0, env.platform.1
        )));
    }
    let policy = if env.insecure_http {
        Scheme::AllowHttp
    } else {
        Scheme::HttpsOnly
    };

    let sums_url = release::sums_url(&env.base, wanted.as_ref());
    let mut body = Vec::new();
    fetch::get(
        &sums_url,
        policy,
        env.timeouts,
        SUMS_MAX_BYTES,
        interrupted,
        &mut body,
    )
    .map_err(|error| match (error, &wanted) {
        (FetchError::NotFound(_), Some(version)) => {
            fail(format!("a versão {version} não existe nas releases"))
        }
        (other, _) => Stop::from(other),
    })?;
    let entry =
        release::parse_sums(&String::from_utf8_lossy(&body), wanted.as_ref()).ok_or_else(|| {
            fail(format!(
                "SHA256SUMS não tem a linha do pacote x86_64: {sums_url}"
            ))
        })?;

    let (installed, found) = (env.installed, entry.version);
    let say = |out: &mut dyn Write, line: String| {
        let _ = writeln!(out, "{line}");
    };
    match (opts.check, wanted.is_some(), installed.cmp(&found)) {
        (true, _, Ordering::Equal) => {
            say(out, format!("Já está na versão {found}, a mais recente."))
        }
        (false, _, Ordering::Equal) => say(out, format!("Já está na versão {found}.")),
        (true, _, Ordering::Greater) => say(
            out,
            format!(
                "A versão instalada ({installed}) é mais nova que a última publicada ({found})."
            ),
        ),
        (true, _, Ordering::Less) => say(
            out,
            format!("Há versão nova: {found} (instalada: {installed}). Rode: sentinel update"),
        ),
        (false, false, Ordering::Greater) => say(
            out,
            format!(
                "A versão instalada ({installed}) é mais nova que a última publicada ({found}); nada a fazer. Use --version para trocar."
            ),
        ),
        (false, _, _) => return install(env, paths, sys, interrupted, policy, &entry, out, err),
    }
    Ok(())
}

/// The `0700` working folder; removed on drop, so on every return, success or error.
struct TempDir(PathBuf);

impl TempDir {
    fn create(parent: &Path) -> Result<TempDir, Stop> {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.subsec_nanos());
        let path = parent.join(format!("update-{}-{nanos}", std::process::id()));
        fs::DirBuilder::new()
            .mode(0o700)
            .create(&path)
            .map_err(|e| fail(format!("não foi possível criar {}: {e}", path.display())))?;
        Ok(TempDir(path))
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// What ran before the install, to put back afterwards what was not running.
struct Snapshot {
    unit: bool,
    active: bool,
    enabled: bool,
    widget: bool,
}

fn stop_if_raised(interrupted: &AtomicBool) -> Result<(), Stop> {
    if interrupted.load(Flag::SeqCst) {
        Err(Stop::Interrupted)
    } else {
        Ok(())
    }
}

/// Runs a binary of the package in its own process group, so the Ctrl-C that reaches `update`
/// does not also kill the package's `install` halfway; retries the brief `ETXTBSY` of a file just written.
fn run_package(binary: &Path, arg: &str) -> std::io::Result<std::process::Output> {
    let mut tries = 0;
    loop {
        match Command::new(binary)
            .arg(arg)
            .stdin(Stdio::null())
            .process_group(0)
            .output()
        {
            Err(e) if e.raw_os_error() == Some(libc::ETXTBSY) && tries < 20 => {
                tries += 1;
                std::thread::sleep(std::time::Duration::from_millis(25));
            }
            other => return other,
        }
    }
}

/// Takes `update.lock` in the state folder; it goes away with the process.
fn take_lock(paths: &Paths) -> Result<File, Stop> {
    let path = paths.state_dir.join("update.lock");
    let file = paths
        .ensure_state_dir()
        .and_then(|()| {
            fs::OpenOptions::new()
                .create(true)
                .truncate(false)
                .write(true)
                .open(&path)
        })
        .map_err(|e| fail(format!("não foi possível gravar {}: {e}", path.display())))?;
    // SAFETY: `flock` on a descriptor this `File` owns.
    if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        return Err(fail("já há outra atualização em andamento"));
    }
    Ok(file)
}

fn writable(dir: &Path) -> bool {
    CString::new(dir.as_os_str().as_bytes())
        // SAFETY: `access` on a NUL-terminated path.
        .is_ok_and(|path| unsafe { libc::access(path.as_ptr(), libc::W_OK) } == 0)
}

#[derive(Debug)]
enum SavedState {
    Missing,
    File { bytes: Vec<u8>, mode: u32 },
    Symlink { target: PathBuf },
    Other,
}

#[derive(Debug)]
struct SavedFile {
    label: &'static str,
    path: PathBuf,
    state: SavedState,
    atomic: bool,
}

impl SavedFile {
    fn capture(label: &'static str, path: PathBuf, atomic: bool) -> Result<Self, Stop> {
        let state = match std::fs::symlink_metadata(&path) {
            // Binaries are replaced by rename, which turns a symlink into a regular file;
            // remember the link itself so the rollback can recreate it without writing
            // through it. Integration files are written through their link, so for them the
            // old saved-content behavior stays.
            Ok(meta) if atomic && meta.file_type().is_symlink() => {
                match std::fs::read_link(&path) {
                    Ok(target) => SavedState::Symlink { target },
                    Err(_) => SavedState::Other,
                }
            }
            Ok(_) => match std::fs::read(&path) {
                Ok(bytes) => {
                    let mode = std::fs::metadata(&path)
                        .map(|meta| meta.permissions().mode() & 0o777)
                        .unwrap_or(0o644);
                    SavedState::File { bytes, mode }
                }
                Err(_) => SavedState::Other,
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => SavedState::Missing,
            Err(e) => {
                return Err(fail(format!(
                    "não foi possível ler {}: {e}",
                    path.display()
                )))
            }
        };
        Ok(Self {
            label,
            path,
            state,
            atomic,
        })
    }

    fn changed_since_capture(&self) -> bool {
        match &self.state {
            SavedState::Missing => std::fs::symlink_metadata(&self.path).is_ok(),
            SavedState::File { bytes, .. } => {
                std::fs::read(&self.path).ok().as_deref() != Some(bytes.as_slice())
            }
            SavedState::Symlink { target } => {
                std::fs::read_link(&self.path).ok().as_deref() != Some(target.as_path())
            }
            SavedState::Other => false,
        }
    }

    /// Puts back what was there before; returns whether anything actually changed.
    fn restore(&self) -> Result<bool, String> {
        match &self.state {
            SavedState::Missing => match std::fs::remove_file(&self.path) {
                Ok(()) => Ok(true),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
                Err(e) => Err(format!(
                    "não foi possível remover {}: {e}",
                    self.path.display()
                )),
            },
            SavedState::File { bytes, mode } => {
                if self.atomic {
                    restore_atomic(&self.path, bytes, *mode).map(|()| true)
                } else {
                    restore_direct(&self.path, bytes, *mode).map(|()| true)
                }
            }
            SavedState::Symlink { target } => restore_symlink(&self.path, target).map(|()| true),
            SavedState::Other => Ok(false),
        }
    }
}

fn restore_direct(path: &Path, bytes: &[u8], mode: u32) -> Result<(), String> {
    let err = |e: std::io::Error| format!("não foi possível restaurar {}: {e}", path.display());
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(err)?;
    }
    std::fs::write(path, bytes).map_err(err)?;
    let mut perms = std::fs::metadata(path).map_err(err)?.permissions();
    perms.set_mode(mode);
    std::fs::set_permissions(path, perms).map_err(err)?;
    Ok(())
}

/// Recreates a symlink with the same target through a temp link and an atomic
/// rename, replacing whatever is at `path` without writing through the link.
fn restore_symlink(path: &Path, target: &Path) -> Result<(), String> {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let err = |e: std::io::Error| format!("não foi possível restaurar {}: {e}", path.display());
    let parent = path
        .parent()
        .ok_or_else(|| err(std::io::Error::other("sem pasta")))?;
    std::fs::create_dir_all(parent).map_err(err)?;
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("arquivo");
    let tmp = parent.join(format!(
        ".{name}.sentinel-restore-{}-{}",
        std::process::id(),
        SEQ.fetch_add(1, Flag::Relaxed)
    ));
    let restored = (|| -> Result<(), String> {
        match std::fs::remove_file(&tmp) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(err(e)),
        }
        std::os::unix::fs::symlink(target, &tmp).map_err(err)?;
        std::fs::rename(&tmp, path).map_err(err)?;
        Ok(())
    })();
    if restored.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    restored
}

/// Restores a binary through a temp file in the same folder and an atomic
/// rename, so replacing a running executable never fails with ETXTBSY.
fn restore_atomic(path: &Path, bytes: &[u8], mode: u32) -> Result<(), String> {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let target = crate::installer::agents::resolve_target(path)
        .map_err(|e| format!("não foi possível restaurar {}: {e}", path.display()))?;
    let err = |e: std::io::Error| format!("não foi possível restaurar {}: {e}", path.display());
    let parent = target
        .parent()
        .ok_or_else(|| err(std::io::Error::other("sem pasta")))?;
    let name = target
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("arquivo");
    let tmp = parent.join(format!(
        ".{name}.sentinel-restore-{}-{}",
        std::process::id(),
        SEQ.fetch_add(1, Flag::Relaxed)
    ));
    let restored = (|| -> Result<(), String> {
        std::fs::write(&tmp, bytes).map_err(err)?;
        let mut perms = std::fs::metadata(&tmp).map_err(err)?.permissions();
        perms.set_mode(mode);
        std::fs::set_permissions(&tmp, perms).map_err(err)?;
        std::fs::rename(&tmp, &target).map_err(err)?;
        Ok(())
    })();
    if restored.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    restored
}

#[derive(Debug, Default)]
struct RestoreReport {
    restored: Vec<&'static str>,
    failed: Vec<String>,
}

fn restore_clause(removed: &[&'static str], report: &RestoreReport) -> String {
    if report.failed.is_empty() && removed == report.restored.as_slice() {
        if removed.is_empty() {
            return String::new();
        }
        return format!(
            "; integrações removidas e restauradas: {}",
            removed.join(", ")
        );
    }
    let mut parts = Vec::new();
    if !removed.is_empty() {
        parts.push(format!("integrações removidas: {}", removed.join(", ")));
    }
    if !report.restored.is_empty() {
        parts.push(format!(
            "integrações restauradas: {}",
            report.restored.join(", ")
        ));
    }
    if !report.failed.is_empty() {
        parts.push(format!("falha ao restaurar: {}", report.failed.join("; ")));
    }
    if parts.is_empty() {
        String::new()
    } else {
        format!("; {}", parts.join("; "))
    }
}

fn read_record(paths: &Paths) -> serde_json::Value {
    std::fs::read_to_string(crate::installer::install_record(paths))
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_else(|| serde_json::json!({}))
}

/// The Grok hook file to remove before installing `to`: going back to a release
/// without Grok, and only when there is something at that path.
fn grok_to_remove(paths: &Paths, sys: &dyn System, from: Version, to: Version) -> Option<PathBuf> {
    if to >= from || to >= FIRST_WITH_GROK {
        return None;
    }
    let file = crate::installer::agents::grok::recorded_file(
        paths,
        read_record(paths).pointer("/agents/integrated/grok"),
        sys.grok_home().as_deref(),
    );
    match std::fs::symlink_metadata(&file) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        _ => Some(file),
    }
}

/// Backup of the agent integrations and binaries a rollback can remove.
struct Rollback {
    cursor: SavedFile,
    opencode: SavedFile,
    /// The Grok hook file, only when the destination does not know it.
    grok: Option<SavedFile>,
    /// The destination does not know the Cursor and opencode integrations.
    before_agents: bool,
    binaries: [SavedFile; 2],
    cursor_had_hooks: bool,
    opencode_had_plugin: bool,
    grok_had_hooks: bool,
    removed: Vec<&'static str>,
}

impl Rollback {
    fn capture(paths: &Paths, before_agents: bool, grok: Option<PathBuf>) -> Result<Self, Stop> {
        let bin = paths.bin_file();
        let widget = bin.with_file_name("sentinel-widget");
        let cursor_had_hooks = crate::installer::agents::cursor::has_sentinel_hooks(paths);
        let opencode_had_plugin = crate::installer::agents::opencode::has_sentinel_plugin(paths);
        let grok_had_hooks = grok
            .as_deref()
            .is_some_and(crate::installer::agents::grok::has_sentinel_hooks);
        Ok(Self {
            grok: grok
                .map(|file| SavedFile::capture("Grok", file, false))
                .transpose()?,
            before_agents,
            grok_had_hooks,
            cursor: SavedFile::capture(
                "Cursor",
                crate::installer::agents::cursor::hooks_file(paths),
                false,
            )?,
            opencode: SavedFile::capture(
                "opencode",
                crate::installer::agents::opencode::plugin_file(paths),
                false,
            )?,
            binaries: [
                SavedFile::capture("sentinel", bin, true)?,
                SavedFile::capture("sentinel-widget", widget, true)?,
            ],
            cursor_had_hooks,
            opencode_had_plugin,
            removed: Vec::new(),
        })
    }

    /// Removes only the integrations the destination does not know. On failure
    /// restores whatever had already been removed and reports it.
    fn remove_integrations(&mut self, paths: &Paths, err: &mut dyn Write) -> Result<(), Stop> {
        if self.before_agents {
            self.remove_cursor_and_opencode(paths)?;
        }
        let Some(saved) = &self.grok else {
            return Ok(());
        };
        let removal = crate::installer::agents::grok::uninstall(&saved.path);
        if saved.changed_since_capture() {
            self.removed.push("Grok");
        }
        match removal {
            Ok(warning) => {
                if let Some(warning) = warning {
                    let _ = writeln!(err, "aviso: Grok: {warning}");
                }
                Ok(())
            }
            Err(e) => {
                let report = self.restore_integrations();
                Err(fail(format!(
                    "não foi possível remover os hooks do Grok antes do downgrade: {e}{}; o binário não foi trocado",
                    restore_clause(&self.removed, &report)
                )))
            }
        }
    }

    fn remove_cursor_and_opencode(&mut self, paths: &Paths) -> Result<(), Stop> {
        let record = read_record(paths);

        let cursor = crate::installer::agents::cursor::uninstall(
            paths,
            record.pointer("/agents/integrated/cursor"),
        );
        if self.cursor.changed_since_capture() {
            self.removed.push("Cursor");
        }
        if let Err(e) = cursor {
            let report = self.restore_integrations();
            return Err(fail(format!(
                "não foi possível remover a integração do Cursor antes do downgrade: {e}{}; o binário não foi trocado",
                restore_clause(&self.removed, &report)
            )));
        }

        let opencode = crate::installer::agents::opencode::uninstall(paths);
        if self.opencode.changed_since_capture() {
            self.removed.push("opencode");
        }
        if let Err(e) = opencode {
            let report = self.restore_integrations();
            return Err(fail(format!(
                "não foi possível remover o plugin do opencode antes do downgrade: {e}{}; o binário não foi trocado",
                restore_clause(&self.removed, &report)
            )));
        }
        Ok(())
    }

    fn restore_integrations(&self) -> RestoreReport {
        let mut report = RestoreReport::default();
        for saved in [&self.cursor, &self.opencode].into_iter().chain(&self.grok) {
            if !saved.changed_since_capture() {
                continue;
            }
            match saved.restore() {
                Ok(true) => report.restored.push(saved.label),
                Ok(false) => {}
                Err(e) => report.failed.push(format!("{}: {e}", saved.label)),
            }
        }
        report
    }

    fn restore_binaries(&self) -> BinaryRestoreReport {
        let mut report = BinaryRestoreReport::default();
        for saved in &self.binaries {
            if !saved.changed_since_capture() {
                continue;
            }
            match saved.restore() {
                Ok(true) => report.restored.push(saved.label),
                Ok(false) => {}
                Err(e) => report.failed.push(format!("{}: {e}", saved.label)),
            }
        }
        report
    }
}

#[derive(Debug, Default)]
struct BinaryRestoreReport {
    restored: Vec<&'static str>,
    failed: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WidgetState {
    Restored,
    NotRestored,
    Unchanged,
}

impl WidgetState {
    fn status(self) -> &'static str {
        match self {
            WidgetState::Restored => "restaurado: sim",
            WidgetState::NotRestored => "restaurado: não",
            WidgetState::Unchanged => "restaurado: não precisou",
        }
    }
}

fn installed_version(paths: &Paths) -> Option<String> {
    let output = Command::new(paths.bin_file())
        .arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8(output.stdout).ok()?;
    let shown = text.trim();
    let raw = shown.strip_prefix("sentinel ").unwrap_or(shown).trim();
    if raw.is_empty() {
        None
    } else if raw.starts_with('v') {
        Some(raw.to_string())
    } else {
        Some(format!("v{raw}"))
    }
}

fn actual_state_phrase(paths: &Paths, version: Option<&str>, widget: &str) -> String {
    let cursor = crate::installer::agents::cursor::has_sentinel_hooks(paths);
    let opencode = crate::installer::agents::opencode::has_sentinel_plugin(paths);
    let hooks = match (cursor, opencode) {
        (true, true) => "com os hooks do Cursor da 0.5.0 e o plugin do opencode",
        (true, false) => "com os hooks do Cursor da 0.5.0 e sem o plugin do opencode",
        (false, true) => "sem os hooks do Cursor e com o plugin do opencode",
        (false, false) => "sem os hooks do Cursor e sem o plugin do opencode",
    };
    let daemon = match version {
        Some(version) => format!("ficou a {version} {hooks}"),
        None => format!("não foi possível ler a versão do binário instalado ({hooks})"),
    };
    format!("{daemon}; {widget}")
}

/// The one command that reinstalls both binaries from a published release, including the
/// widget, even when the restored version is already the latest.
fn recovery_command(version: Option<&str>) -> String {
    let command = crate::version::UPDATE_COMMAND;
    match version {
        Some(version) => command.replacen("| sh", &format!("| SENTINEL_VERSION={version} sh"), 1),
        None => command.to_string(),
    }
}

#[allow(clippy::too_many_arguments)]
fn restore_after_failed_install(
    paths: &Paths,
    sys: &dyn System,
    before: &Snapshot,
    backup: &Rollback,
    binary_changed: bool,
    to: Version,
    from: Version,
    err: &mut dyn Write,
) -> String {
    let mut warn = |what: String| {
        let _ = writeln!(err, "aviso: {what}");
    };

    let had_unit = before.unit || systemd::unit_file(paths).is_file();
    let may_run = had_unit || before.active || sys.daemon_active();
    if let Err(e) = sys.systemctl(&["stop", systemd::UNIT]) {
        if may_run {
            warn(format!("não foi possível parar o daemon: {e}"));
        }
    }
    let widget_path = paths.bin_file().with_file_name("sentinel-widget");
    if let Err(e) = sys.stop_widget(&widget_path, WidgetStop::Installed) {
        warn(format!("não foi possível fechar o widget: {e}"));
    }

    let binary_report = backup.restore_binaries();
    let binary_failures = binary_report.failed;
    let sentinel_failed = binary_failures
        .iter()
        .any(|failure| failure.starts_with("sentinel:"));
    let widget_state = if binary_report.restored.contains(&"sentinel-widget") {
        WidgetState::Restored
    } else if binary_failures
        .iter()
        .any(|failure| failure.starts_with("sentinel-widget:"))
    {
        WidgetState::NotRestored
    } else {
        WidgetState::Unchanged
    };
    if !binary_failures.is_empty() {
        warn(format!(
            "os binários em {} mudaram durante a instalação que falhou; confira com sentinel --version",
            paths.bin_file().parent().unwrap_or(Path::new(".")).display()
        ));
    }
    let integration_restore_skipped = !binary_failures.is_empty();
    let integration_report = if integration_restore_skipped {
        RestoreReport::default()
    } else {
        backup.restore_integrations()
    };

    let cursor_now = crate::installer::agents::cursor::has_sentinel_hooks(paths);
    let opencode_now = crate::installer::agents::opencode::has_sentinel_plugin(paths);
    let grok_now = backup
        .grok
        .as_ref()
        .is_some_and(|saved| crate::installer::agents::grok::has_sentinel_hooks(&saved.path));
    let hooks_mismatch = !integration_restore_skipped
        && (cursor_now != backup.cursor_had_hooks
            || opencode_now != backup.opencode_had_plugin
            || grok_now != backup.grok_had_hooks);
    let restoration_failed =
        !binary_failures.is_empty() || !integration_report.failed.is_empty() || hooks_mismatch;

    if before.unit && !before.enabled {
        if let Err(e) = sys.systemctl(&["disable", systemd::UNIT]) {
            warn(format!("não foi possível desabilitar o daemon: {e}"));
        }
    }
    if before.active {
        if let Err(e) = sys.systemctl(&["restart", systemd::UNIT]) {
            warn(format!("não foi possível reiniciar o daemon: {e}"));
        }
    }
    if before.widget {
        if let Err(e) = sys.start_widget(&widget_path) {
            warn(format!("não foi possível reabrir o widget: {e}"));
        }
    }

    let no_changes = !binary_changed && backup.removed.is_empty();
    if no_changes && !restoration_failed {
        return format!(
            "a instalação de {to} falhou; a {from} continua instalada{}",
            if widget_path.is_file() {
                ""
            } else {
                "; sem widget instalado"
            }
        );
    }

    let version = installed_version(paths);
    let widget = if widget_path.is_file() {
        let widget_version = match widget_state {
            WidgetState::NotRestored => to.to_string(),
            WidgetState::Restored | WidgetState::Unchanged => {
                if sentinel_failed {
                    from.to_string()
                } else {
                    version.clone().unwrap_or_else(|| from.to_string())
                }
            }
        };
        format!("widget: {widget_version} ({})", widget_state.status())
    } else {
        "sem widget instalado".to_string()
    };
    let mut actual = actual_state_phrase(paths, version.as_deref(), &widget);
    if backup.grok_had_hooks {
        actual.push_str(if grok_now {
            "; com os hooks do Grok"
        } else {
            "; sem os hooks do Grok"
        });
    }
    if restoration_failed {
        let mut parts = vec![format!("a instalação de {to} falhou")];
        if !binary_failures.is_empty() {
            parts.push(format!(
                "não foi possível restaurar os binários: {}",
                binary_failures.join("; ")
            ));
            if !backup.removed.is_empty() {
                parts.push(format!(
                    "as integrações {} ficaram removidas e não foram restauradas",
                    backup.removed.join(", ")
                ));
            }
        }
        if !integration_report.failed.is_empty() {
            parts.push(format!(
                "não foi possível restaurar as integrações: {}",
                integration_report.failed.join("; ")
            ));
            if !backup.removed.is_empty() {
                parts.push(format!(
                    "as integrações removidas foram: {}",
                    backup.removed.join(", ")
                ));
            }
        }
        if hooks_mismatch {
            parts.push("os hooks dos agentes não conferem com o estado anterior".to_string());
        }
        parts.push(format!("estado verificado: {actual}"));
        let to_text = to.to_string();
        let pinned_to_target = version.as_deref() == Some(to_text.as_str());
        parts.push(format!(
            "para recuperar rode: {}",
            recovery_command(version.as_deref())
        ));
        if pinned_to_target && to < from {
            parts.push(format!("aviso: esse comando conclui o downgrade para {to}"));
        }
        return parts.join("; ");
    }
    let clause = restore_clause(&backup.removed, &integration_report);
    match version {
        Some(_) => format!(
            "a instalação de {to} falhou; restauração concluída; estado verificado: {actual}{clause}"
        ),
        None => format!("a instalação de {to} falhou; a {from} continua instalada{clause}"),
    }
}

/// Puts back what was not running before the install, which starts the daemon and the widget.
fn reconcile(paths: &Paths, sys: &dyn System, before: &Snapshot, err: &mut dyn Write) {
    let mut warn = |what: String| {
        let _ = writeln!(err, "aviso: {what}");
    };
    // Only a unit that already existed: without one this is a new install, and it decides.
    if before.unit {
        if !before.enabled {
            if let Err(e) = sys.systemctl(&["disable", systemd::UNIT]) {
                warn(format!("não foi possível desabilitar o daemon: {e}"));
            }
        }
        if !before.active {
            if let Err(e) = sys.systemctl(&["stop", systemd::UNIT]) {
                warn(format!("não foi possível parar o daemon: {e}"));
            }
        }
    }
    if !before.widget && sys.widget_running() {
        let widget = paths.bin_file().with_file_name("sentinel-widget");
        if let Err(e) = sys.stop_widget(&widget, WidgetStop::Installed) {
            warn(format!("não foi possível fechar o widget: {e}"));
        }
    }
}

/// Downloads the package, verifies it and installs it with its own `sentinel install`.
#[allow(clippy::too_many_arguments)]
fn install(
    env: &Env,
    paths: &Paths,
    sys: &dyn System,
    interrupted: &AtomicBool,
    policy: Scheme,
    entry: &Entry,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<(), Stop> {
    let (from, to) = (env.installed, entry.version);
    let bin_dir = paths.bin_file().parent().map(Path::to_path_buf);
    if let Some(dir) = bin_dir.filter(|d| d.exists() && !writable(d)) {
        return Err(fail(format!("não foi possível gravar {}", dir.display())));
    }
    let tmp = TempDir::create(&env.tmp_dir)?;

    let tarball = tmp.0.join(&entry.tarball);
    let url = release::tarball_url(&env.base, &to, &entry.tarball);
    let mut file = File::create(&tarball).map_err(|e| {
        fail(format!(
            "não foi possível gravar {}: {e}",
            tarball.display()
        ))
    })?;
    fetch::get(
        &url,
        policy,
        env.timeouts,
        TARBALL_MAX_BYTES,
        interrupted,
        &mut file,
    )?;
    drop(file);
    stop_if_raised(interrupted)?;

    let found = package::sha256_hex(&tarball)
        .map_err(|e| fail(format!("não foi possível ler {}: {e}", tarball.display())))?;
    if found != entry.sha256 {
        return Err(fail(format!(
            "SHA-256 não confere para {}; nada foi alterado",
            entry.tarball
        )));
    }
    // After the checksum: until here only the working folder was written (UPD-04).
    let _lock = take_lock(paths)?;

    let pkg = tmp.0.join("pkg");
    fs::create_dir(&pkg).map_err(|e| fail(format!("{}: {e}", pkg.display())))?;
    package::extract(&tarball, &pkg).map_err(|e| {
        fail(e.replacen(
            "conteúdo inesperado no pacote",
            "o pacote tem conteúdo inesperado",
            1,
        ))
    })?;
    stop_if_raised(interrupted)?;

    let shown = run_package(&pkg.join("sentinel"), "--version")
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .unwrap_or_default();
    if shown.trim() != format!("sentinel {}.{}.{}", to.0, to.1, to.2) {
        return Err(fail(format!("o pacote não é da versão {to}")));
    }
    stop_if_raised(interrupted)?;

    let mut rollback = None;
    let before_agents = to < FIRST_WITH_AGENT_INTEGRATIONS;
    let grok = grok_to_remove(paths, sys, from, to);
    if before_agents || grok.is_some() {
        let mut backup = Rollback::capture(paths, before_agents, grok)?;
        backup.remove_integrations(paths, err)?;
        rollback = Some(backup);
    }

    let before = Snapshot {
        unit: systemd::unit_file(paths).is_file(),
        active: sys.daemon_active(),
        enabled: sys.daemon_enabled(),
        widget: sys.widget_running(),
    };
    let digests_before = binary_digests(paths);
    let ran = run_package(&pkg.join("sentinel"), "install");

    let installed = match ran {
        Ok(output) => {
            let _ = out.write_all(&output.stdout);
            let _ = err.write_all(&output.stderr);
            output.status.success()
        }
        Err(e) => {
            let _ = writeln!(
                err,
                "aviso: não foi possível rodar o install do pacote: {e}"
            );
            false
        }
    };
    if !installed {
        if let Some(backup) = &rollback {
            let binary_changed = binary_digests(paths) != digests_before;
            let message = restore_after_failed_install(
                paths,
                sys,
                &before,
                backup,
                binary_changed,
                to,
                from,
                err,
            );
            stop_if_raised(interrupted)?;
            return Err(fail(message));
        }
        reconcile(paths, sys, &before, err);
        if binary_digests(paths) != digests_before {
            let _ = writeln!(
                err,
                "aviso: os binários em {} mudaram durante a instalação que falhou; confira com sentinel --version",
                paths.bin_file().parent().unwrap_or(Path::new(".")).display()
            );
        }
        stop_if_raised(interrupted)?;
        return Err(fail(format!(
            "a instalação de {to} falhou; a {from} continua instalada"
        )));
    }
    reconcile(paths, sys, &before, err);
    let verb = if to < from { "Revertido" } else { "Atualizado" };
    let _ = writeln!(out, "{verb} de {from} para {to}.");
    if let Some(backup) = &rollback {
        if !backup.removed.is_empty() {
            let _ = writeln!(
                out,
                "Integrações removidas antes do downgrade: {}.",
                backup.removed.join(", ")
            );
        }
    }
    if to < FIRST_WITH_UPDATE {
        let _ = writeln!(
            out,
            "Aviso: a {to} não tem sentinel update; para atualizar de novo use: {}",
            crate::version::UPDATE_COMMAND
        );
    }
    // A signal that came while the install ran does not hide that it finished.
    stop_if_raised(interrupted)
}

/// SHA-256 of the two installed binaries (`None` when absent), to notice a failed install that
/// left them changed.
fn binary_digests(paths: &Paths) -> [Option<String>; 2] {
    let bin = paths.bin_file();
    [bin.clone(), bin.with_file_name("sentinel-widget")].map(|path| package::sha256_hex(&path).ok())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn restores_a_binary_over_an_executable_in_use_with_rename() {
        let dir = std::env::temp_dir().join(format!(
            "sentinel-update-atomic-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.subsec_nanos())
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let target = dir.join("running");
        let shell = std::fs::read("/bin/sh").unwrap();
        std::fs::write(&target, &shell).unwrap();
        let mut perms = std::fs::metadata(&target).unwrap().permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&target, perms).unwrap();
        let mut child = Command::new(&target)
            .arg("-c")
            .arg("sleep 30")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        std::thread::sleep(Duration::from_millis(50));
        assert!(
            child.try_wait().unwrap().is_none(),
            "child did not stay alive"
        );

        let replacement = b"restored-bytes";
        restore_atomic(&target, replacement, 0o755)
            .expect("atomic rename must replace an executable in use");
        assert_eq!(std::fs::read(&target).unwrap(), replacement);
        let mode = std::fs::metadata(&target).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o755);

        let _ = child.kill();
        let _ = child.wait();
        let _ = std::fs::remove_dir_all(&dir);
    }
}
