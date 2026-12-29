//! "Abrir sessão", best-effort (RF-17, AD-003). In order: focus the window on
//! X11; when the session runs inside Orca, activate that worktree in Orca;
//! otherwise open a terminal running `claude --resume`; else hand over the
//! session directory.

use crate::agent::Agent;
use crate::notifier::Notifier;
use crate::procinfo::{self, ProcId, ProcRoot};
use crate::protocol::{NotificationSpec, SessionOrigin, Urgency};
use crate::render::escape;
use std::collections::HashMap;
use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

mod orca;
pub(crate) use orca::worktree_display_name_cancellable;

/// How long the Orca CLI may take to list or activate a worktree.
const ORCA_TIMEOUT: Duration = Duration::from_secs(5);

/// A flag shared with a running query: setting it stops the child and, for a
/// query that opens nothing, its whole process group. The daemon sets it on
/// SIGINT/SIGTERM so a hung lookup finishes well inside a second.
#[derive(Debug, Clone, Default)]
pub struct Cancel {
    flag: Arc<AtomicBool>,
}

impl Cancel {
    pub fn new() -> Cancel {
        Cancel::default()
    }

    pub fn cancel(&self) {
        self.flag.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.flag.load(Ordering::SeqCst)
    }
}

/// The environment that decides the path, passed in so tests need no global env.
#[derive(Debug, Clone, Default)]
pub struct FocusEnv {
    pub display: Option<String>,
    pub session_type: Option<String>,
    pub path: Option<OsString>,
    /// The Orca CLI, resolved explicitly: on this machine `/usr/bin/orca` is the
    /// GNOME screen reader, so the bare name must never be used.
    pub orca_cli: Option<PathBuf>,
    /// Where the live-PID check reads; tests point it at a fake `/proc`.
    pub proc_root: ProcRoot,
}

impl FocusEnv {
    pub fn from_process() -> FocusEnv {
        let path = std::env::var_os("PATH");
        FocusEnv {
            display: std::env::var("DISPLAY").ok(),
            session_type: std::env::var("XDG_SESSION_TYPE").ok(),
            orca_cli: resolve_orca_cli(path.as_deref()),
            path,
            proc_root: ProcRoot::system(),
        }
    }

    fn wayland(&self) -> bool {
        self.session_type.as_deref() == Some("wayland")
    }

    /// X11 only when `DISPLAY` is set and the session is not Wayland.
    pub fn x11(&self) -> bool {
        self.display.as_deref().is_some_and(|d| !d.is_empty()) && !self.wayland()
    }

    /// `wl-copy` on Wayland, `xclip` on X11, when found on `PATH`.
    fn clipboard(&self) -> Option<(PathBuf, &'static [&'static str])> {
        let (name, args): (&str, &'static [&'static str]) = if self.wayland() {
            ("wl-copy", &[])
        } else if self.x11() {
            ("xclip", &["-selection", "clipboard"])
        } else {
            return None;
        };
        self.tool(name).map(|p| (p, args))
    }

    fn tool(&self, name: &str) -> Option<PathBuf> {
        std::env::split_paths(self.path.as_ref()?)
            .map(|dir| dir.join(name))
            .find(|p| is_executable(p))
    }

    /// Only `gnome-terminal`: `x-terminal-emulator` does not understand the
    /// options used below (AD-028, debt 2 of `tasks.md`).
    fn terminal(&self) -> Option<PathBuf> {
        self.tool("gnome-terminal")
    }
}

/// The Orca CLI, never the Gnome screen reader: `ORCA_CLI_COMMAND`, then
/// `ORCA_CLI_BIN_DIR/orca`, then the shim the app installs, then the first
/// `/usr/bin`-style `orca` that really is the CLI.
fn resolve_orca_cli(path: Option<&std::ffi::OsStr>) -> Option<PathBuf> {
    if let Some(command) = std::env::var_os("ORCA_CLI_COMMAND") {
        let command = PathBuf::from(command);
        if is_executable(&command) {
            return Some(command);
        }
    }
    if let Some(dir) = std::env::var_os("ORCA_CLI_BIN_DIR") {
        let candidate = PathBuf::from(dir).join("orca");
        if is_executable(&candidate) {
            return Some(candidate);
        }
    }
    let home = std::env::var_os("HOME")?;
    let shim = PathBuf::from(&home).join(".config/orca/linux-orca-cli-shim/orca");
    if is_executable(&shim) {
        return Some(shim);
    }
    // Last resort: a PATH entry named `orca` that is not the screen reader.
    std::env::split_paths(path?)
        .map(|dir| dir.join("orca"))
        .find(|p| is_executable(p) && !is_screen_reader(p))
}

/// The screen reader ships as an ELF binary at `/usr/bin/orca`; the Orca CLI is
/// a shell script that execs the app. Anything unreadable counts as the CLI, so
/// a missing file never blocks resolution.
fn is_screen_reader(p: &Path) -> bool {
    let Ok(bytes) = std::fs::read(p) else {
        return false;
    };
    bytes.starts_with(b"\x7fELF")
}

fn is_executable(p: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

/// The session to open.
#[derive(Debug, Clone)]
pub struct Target {
    /// The raw session id; `Agent::resume_command` takes the same one.
    pub id: String,
    pub name: String,
    pub cwd: String,
    /// The agent's process verified by the daemon on arrival (AD-028, AD-058).
    pub claude: Option<ProcId>,
    pub agent: Agent,
    /// The stored origin of the session (AD-048).
    pub origin: Option<SessionOrigin>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusOutcome {
    /// The window was activated (X11), or the Orca worktree was opened.
    Focused,
    /// A terminal was started running `claude --resume`.
    Terminal,
    /// The directory went to the clipboard, and the notice says the window
    /// could not be opened.
    Copied,
    /// The notice with the reason and the directory was shown.
    Shown,
}

pub async fn open_session(
    target: &Target,
    env: &FocusEnv,
    notifier: &dyn Notifier,
) -> FocusOutcome {
    if let Some(origin) = target.origin.as_ref() {
        if origin.kind == "orca" {
            return orca::open_orca(origin, target, env, notifier).await;
        }
    }
    let proc_root = env.proc_root.clone();
    let opencode = target.agent == Agent::Opencode;
    // opencode's pid is the shared server, not this session: never focus by it.
    if !opencode && env.x11() {
        if let (Some(display), Some(id)) = (env.display.clone(), target.claude) {
            let pid = id.pid;
            let focused = tokio::task::spawn_blocking(move || x11_focus(&display, pid).is_some())
                .await
                .unwrap_or(false);
            if focused {
                return FocusOutcome::Focused;
            }
        }
    }
    if let Some(orca) = env.orca_cli.clone() {
        let worktree = tokio::task::spawn_blocking({
            let target = target.clone();
            let orca = orca.clone();
            move || worktree_for(&target, &orca)
        })
        .await
        .ok()
        .flatten();
        if let Some(worktree) = worktree {
            if activate_worktree(&orca, &worktree).await {
                return FocusOutcome::Focused;
            }
        }
    }
    if opencode {
        // No terminal and no pid: show the directory and the resume command.
        // The spec asks for this notice, not a clipboard copy (AGE-09).
        let command = target.agent.resume_command(&target.id).join(" ");
        let body = format!("Sessão em {}: {command}", target.cwd);
        let _ = notifier
            .show(NotificationSpec {
                title: escape(&target.name),
                body: escape(&body),
                actions: Vec::new(),
                urgency: Urgency::Normal,
                replaces_id: None,
            })
            .await;
        return FocusOutcome::Shown;
    }
    // Resuming starts a second agent on the same conversation, so only do it
    // when the original process is known and gone: the same pid with the same
    // `starttime` still is the agent. Without a known process there is nothing
    // to prove it gone, so it falls through to the notice (AD-028).
    let claude_live = target
        .claude
        .is_some_and(|id| proc_root.is_live_agent(id, target.agent));
    if target.claude.is_some() && !claude_live {
        if let Some(terminal) = env.terminal() {
            let target = target.clone();
            let started =
                tokio::task::spawn_blocking(move || resume_in_terminal(&terminal, &target))
                    .await
                    .unwrap_or(false);
            if started {
                return FocusOutcome::Terminal;
            }
        }
    }
    let reason = if claude_live {
        orca::Reason::ClaudeRunning
    } else if target.claude.is_none() {
        orca::Reason::ClaudeUnknown
    } else if env.terminal().is_none() {
        orca::Reason::NoTerminal
    } else {
        orca::Reason::TerminalFailed
    };
    orca::notify_failure(reason, target, env, notifier).await
}

/// The worktree the session runs in, blocking. opencode's process is the
/// shared server, so only the directory decides; Claude and Cursor keep the
/// environment rule first (AD-065).
pub fn worktree_for(target: &Target, cli: &Path) -> Option<String> {
    if target.agent != Agent::Opencode {
        if let Some(id) = target.claude {
            if let Some(worktree) = worktree_from_env(id.pid) {
                return Some(worktree);
            }
        }
    }
    worktree_by_path(cli, &target.cwd)
}

/// `ORCA_WORKTREE_ID` from the process or one of its ancestors.
fn worktree_from_env(pid: u32) -> Option<String> {
    let mut current = pid;
    for _ in 0..16 {
        let environ = std::fs::read(format!("/proc/{current}/environ")).ok()?;
        for entry in environ.split(|b| *b == 0) {
            if let Some(rest) = entry.strip_prefix(b"ORCA_WORKTREE_ID=") {
                let id = String::from_utf8_lossy(rest).into_owned();
                if !id.is_empty() {
                    return Some(id);
                }
            }
        }
        match parent_pid(current) {
            Some(parent) if parent > 1 && parent != current => current = parent,
            _ => return None,
        }
    }
    None
}

/// The `worktreeId` whose path holds `cwd`.
fn worktree_by_path(cli: &Path, cwd: &str) -> Option<String> {
    let output = run_with_timeout(cli, &["worktree", "ps", "--json"])?;
    let listing: serde_json::Value = serde_json::from_slice(&output).ok()?;
    let worktrees = listing.get("result")?.get("worktrees")?.as_array()?;
    let cwd = Path::new(cwd);
    let mut best: Option<(usize, String)> = None;
    for worktree in worktrees {
        let path = worktree.get("path")?.as_str()?;
        if !contains(cwd, Path::new(path)) {
            continue;
        }
        let Some(id) = worktree.get("worktreeId").and_then(|v| v.as_str()) else {
            continue;
        };
        let depth = Path::new(path).components().count();
        if best.as_ref().is_none_or(|(known, _)| depth > *known) {
            best = Some((depth, id.to_string()));
        }
    }
    best.map(|(_, id)| id)
}

/// `cwd` equal to `path` or inside it.
fn contains(cwd: &Path, path: &Path) -> bool {
    cwd == path || (cwd.starts_with(path) && cwd.components().count() > path.components().count())
}

/// `worktree activate` and `ok: true` in the reply.
async fn activate_worktree(cli: &Path, worktree: &str) -> bool {
    let cli = cli.to_owned();
    let selector = format!("id:{worktree}");
    tokio::task::spawn_blocking(move || {
        let Some(output) = run_with_timeout(
            &cli,
            &["worktree", "activate", "--worktree", &selector, "--json"],
        ) else {
            return false;
        };
        serde_json::from_slice::<serde_json::Value>(&output)
            .ok()
            .and_then(|json| json.get("ok").and_then(|ok| ok.as_bool()))
            .is_some_and(|ok| ok)
    })
    .await
    .unwrap_or(false)
}

/// Runs `program args…` and returns stdout only when it exits 0; a non-zero
/// exit is a failed run, as in AD-028 (the no-origin path).
fn run_with_timeout(program: &Path, args: &[&str]) -> Option<Vec<u8>> {
    run_with_timeout_in(program, args, ORCA_TIMEOUT)
}

/// Keeps the stdout of a failed exit too: the Orca CLI exits 1 and still prints
/// its JSON error (ABR-40, ABR-43), and the with-origin path reads that JSON.
fn run_with_timeout_any(program: &Path, args: &[&str]) -> Option<Vec<u8>> {
    run_with_timeout_in_status(program, args, ORCA_TIMEOUT, OnTimeout::KillChild, None)
        .map(|(_, stdout)| stdout)
}

/// What a run that passes its limit takes down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OnTimeout {
    /// The direct child only: the CLI may have opened the Orca app (AD-028).
    KillChild,
    /// The child's whole process group, for a query that opens nothing: what
    /// it spawned would otherwise stay behind (AD-068).
    KillGroup,
}

/// Kills the process group led by `id`, created by us with `process_group(0)`.
fn kill_owned_group(id: u32) {
    if let Ok(group) = libc::pid_t::try_from(id) {
        // SAFETY: a plain syscall. Only a child we started as its own group
        // leader reaches this; the group id is that child's pid, never the
        // daemon's own group.
        unsafe { libc::kill(-group, libc::SIGKILL) };
    }
}

/// Kills what [`OnTimeout`] says and waits for the child.
fn stop(child: &mut std::process::Child, on_timeout: OnTimeout) {
    if on_timeout == OnTimeout::KillGroup {
        // The child leads its group and is not reaped yet, so the id cannot
        // name another group.
        kill_owned_group(child.id());
    }
    let _ = child.kill();
    let _ = child.wait();
}

/// A keeper process for a CLI child that owns a process group. It blocks on
/// the read end of a pipe whose write end only the daemon holds. If the daemon
/// is killed with SIGKILL the kernel closes that end, the keeper wakes and
/// kills the CLI's group, so no descendant of the CLI survives the daemon.
/// On a normal return dropping the guard closes the write end and the keeper
/// exits after the group was already killed or the CLI already exited.
struct GroupGuard {
    death: Option<std::fs::File>,
    keeper: Option<std::process::Child>,
}

impl GroupGuard {
    fn spawn(pgid: u32) -> Option<GroupGuard> {
        use std::os::unix::io::FromRawFd;
        let mut fds = [0; 2];
        // SAFETY: plain pipe2 call with a two-element array.
        if unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC) } != 0 {
            return None;
        }
        // SAFETY: both descriptors came from pipe2 and are owned here.
        let read = unsafe { std::fs::File::from_raw_fd(fds[0]) };
        let write = unsafe { std::fs::File::from_raw_fd(fds[1]) };
        // `read` blocks until the daemon writes "done" on a normal return, or
        // until EOF when the daemon dies (including SIGKILL). Only the EOF
        // path kills the negative group id given as $1.
        let script =
            "if IFS= read -r _; then exit 0; fi\nkill -s KILL -- -\"$1\" 2>/dev/null || true\n";
        let keeper = Command::new("/bin/sh")
            .arg("-c")
            .arg(script)
            .arg("sentinel-orca-group-keeper")
            .arg(pgid.to_string())
            .stdin(Stdio::from(read))
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        Some(GroupGuard {
            death: Some(write),
            keeper: Some(keeper),
        })
    }
}

impl Drop for GroupGuard {
    fn drop(&mut self) {
        if let Some(mut death) = self.death.take() {
            let _ = death.write_all(b"done\n");
            drop(death);
        }
        if let Some(mut keeper) = self.keeper.take() {
            let _ = keeper.wait();
        }
    }
}

/// Sets `PR_SET_PDEATHSIG` to SIGKILL so the child we start dies with the
/// daemon even on SIGKILL. The ppid check closes the race where the daemon
/// died between fork and `prctl`.
fn die_with_parent(command: &mut Command) {
    use std::os::unix::process::CommandExt;
    let parent = std::process::id() as libc::pid_t;
    // SAFETY: only async-signal-safe syscalls run in the forked child here.
    unsafe {
        command.pre_exec(move || {
            if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL) == -1 {
                return Err(std::io::Error::last_os_error());
            }
            if libc::getppid() != parent {
                libc::raise(libc::SIGKILL);
            }
            Ok(())
        });
    }
}

/// `execve` fails with `ETXTBSY` while the file is open for writing by some
/// process. That is transient: POSIX says to try again, and the writer (an
/// installer updating the CLI, or a test fixture another test thread has just
/// written) closes it within milliseconds. Every spawn in this module goes
/// through here, retried only for that errno, within a time budget rather than
/// a fixed count so a slow machine does not run out of attempts.
fn spawn_retrying(command: &mut Command) -> std::io::Result<std::process::Child> {
    const BUDGET: Duration = Duration::from_secs(1);
    let started = std::time::Instant::now();
    loop {
        match command.spawn() {
            Err(e)
                if e.kind() == std::io::ErrorKind::ExecutableFileBusy
                    && started.elapsed() < BUDGET =>
            {
                std::thread::sleep(Duration::from_millis(10));
            }
            other => return other,
        }
    }
}

/// Reads the child's stdout in chunks and streams them, so a descendant that
/// inherits the pipe never keeps the caller waiting for end-of-stream. Once the
/// child exits the daemon reads for 200 ms more and drops the reader thread: it
/// kills nothing, so a lingering grandchild may outlive the call (AD-028).
fn run_with_timeout_in(program: &Path, args: &[&str], limit: Duration) -> Option<Vec<u8>> {
    let (success, stdout) =
        run_with_timeout_in_status(program, args, limit, OnTimeout::KillChild, None)?;
    success.then_some(stdout)
}

fn run_with_timeout_in_status(
    program: &Path,
    args: &[&str],
    limit: Duration,
    on_timeout: OnTimeout,
    cancel: Option<&Cancel>,
) -> Option<(bool, Vec<u8>)> {
    if cancel.is_some_and(|flag| flag.is_cancelled()) {
        return None;
    }
    let mut command = Command::new(program);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    if on_timeout == OnTimeout::KillGroup {
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
    }
    die_with_parent(&mut command);
    let mut child = match spawn_retrying(&mut command) {
        Ok(child) => child,
        // Never silent: a spawn that fails is why `Abrir` falls back to the
        // notice, and the old `.ok()?` dropped the reason on the floor.
        Err(e) => {
            eprintln!("sentinel focus: {} não executou: {e}", program.display());
            return None;
        }
    };
    // Only the group created by `process_group(0)` gets a keeper. A child with
    // no group of its own (AD-028: activate may open the Orca app) is left to
    // `PR_SET_PDEATHSIG` alone.
    let _group_guard = if on_timeout == OnTimeout::KillGroup {
        GroupGuard::spawn(child.id())
    } else {
        None
    };
    // Read in chunks and stream them: waiting for end-of-stream never returns
    // while a descendant holds the write end, and the output already produced
    // would be lost.
    let mut pipe = child.stdout.take()?;
    let (tx, rx) = std::sync::mpsc::channel::<Vec<u8>>();
    let reader = std::thread::spawn(move || {
        let mut buf = [0u8; 8192];
        loop {
            match std::io::Read::read(&mut pipe, &mut buf) {
                Ok(0) | Err(_) => return,
                Ok(n) => {
                    if tx.send(buf[..n].to_vec()).is_err() {
                        return;
                    }
                }
            }
        }
    });
    let started = std::time::Instant::now();
    let mut stdout = Vec::new();
    let mut eof = false;
    let status = loop {
        if cancel.is_some_and(|flag| flag.is_cancelled()) {
            stop(&mut child, on_timeout);
            return None;
        }
        // Drain whatever has arrived, bounded by the deadline.
        loop {
            if cancel.is_some_and(|flag| flag.is_cancelled()) {
                break;
            }
            let left = limit.saturating_sub(started.elapsed());
            if left.is_zero() {
                break;
            }
            match rx.recv_timeout(left.min(Duration::from_millis(20))) {
                Ok(chunk) => stdout.extend_from_slice(&chunk),
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                    eof = true;
                    break;
                }
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => break,
            }
        }
        if cancel.is_some_and(|flag| flag.is_cancelled()) {
            stop(&mut child, on_timeout);
            return None;
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if started.elapsed() > limit => {
                stop(&mut child, on_timeout);
                return None;
            }
            Ok(None) => {}
            // The old `try_wait().ok()?` returned `None` here, which `open`
            // read as "the CLI failed" with no trace at all. Say so instead.
            Err(e) => {
                eprintln!(
                    "sentinel focus: {} não pôde ser consultado: {e}",
                    program.display()
                );
                stop(&mut child, on_timeout);
                return None;
            }
        }
    };
    // The child has exited. In the group-kill path, kill whatever it left in
    // the group we created also on success, so no descendant survives the call.
    if on_timeout == OnTimeout::KillGroup {
        kill_owned_group(child.id());
    }
    // Collect what is still buffered in the pipe, but do not wait for EOF: a
    // lingering grandchild may never close it.
    if !eof {
        let deadline = std::time::Instant::now() + Duration::from_millis(200);
        while let Ok(chunk) =
            rx.recv_timeout(deadline.saturating_duration_since(std::time::Instant::now()))
        {
            stdout.extend_from_slice(&chunk);
        }
        // The reader may still be blocked on a descendant's write end. It is
        // detached on purpose: the process leaves with the daemon.
        drop(reader);
    }
    Some((status.success(), stdout))
}

/// Session ids safe to place on a shell command line: letters, digits, `.`, `_`,
/// `-`. Rejects anything that could break out of the quoting.
pub fn resumable_id(id: &str) -> Option<&str> {
    (!id.is_empty()
        && id.len() <= 128
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-')))
    .then_some(id)
}

/// Opens a terminal in the session directory running the agent's resume command.
fn resume_in_terminal(terminal: &Path, target: &Target) -> bool {
    let Some(id) = resumable_id(&target.id) else {
        return false;
    };
    if !Path::new(&target.cwd).is_dir() {
        return false;
    }
    let resume = target.agent.resume_command(id);
    // The agents are mise shims, so the terminal needs a login shell to find
    // them. `$1`/`$2` arrive as separate argv entries, so neither value is
    // parsed by the shell: the id can never break out of its quoting.
    let script = format!("cd \"$1\" && {} {} \"$2\"", resume[0], resume[1]);
    let mut command = Command::new(terminal);
    command
        .arg(format!("--working-directory={}", target.cwd))
        .arg("--")
        .arg("bash")
        .arg("-lc")
        .arg(script)
        .arg("sentinel-resume")
        .arg(&target.cwd)
        .arg(&resume[2])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    detach(&mut command);
    let Ok(mut child) = spawn_retrying(&mut command) else {
        return false;
    };
    // Reap the launcher off the caller's thread so it leaves no zombie, without
    // ever waiting on the terminal itself.
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    true
}

/// Starts the child in its own session so it outlives the daemon and is not
/// reaped with it; the caller drops the handle.
fn detach(command: &mut Command) {
    use std::os::unix::process::CommandExt;
    // `setsid()` in the child, before `exec`.
    unsafe {
        command.pre_exec(|| {
            if libc_setsid() == -1 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
}

extern "C" {
    #[link_name = "setsid"]
    fn libc_setsid() -> i32;
}

/// Pipes `dir` into the clipboard tool; true when it exits successfully.
/// A path with a control character is not copied.
fn copy(tool: &Path, args: &[&str], dir: &str) -> bool {
    if dir.chars().any(char::is_control) {
        return false;
    }
    let mut command = Command::new(tool);
    command
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let Ok(mut child) = spawn_retrying(&mut command) else {
        return false;
    };
    let wrote = child
        .stdin
        .take()
        .is_some_and(|mut s| s.write_all(dir.as_bytes()).is_ok());
    child.wait().is_ok_and(|s| s.success()) && wrote
}

/// Parent pid from `/proc/<pid>/stat` of the live tree.
fn parent_pid(pid: u32) -> Option<u32> {
    procinfo::parent_pid(&ProcRoot::system(), pid)
}

/// Activates the window whose `_NET_WM_PID` is `pid` or one of its ancestors.
fn x11_focus(display: &str, pid: u32) -> Option<()> {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{AtomEnum, ClientMessageEvent, ConnectionExt, EventMask, Window};

    let (conn, screen) = x11rb::connect(Some(display)).ok()?;
    let root = conn.setup().roots.get(screen)?.root;
    let atom = |name: &[u8]| -> Option<u32> {
        Some(conn.intern_atom(false, name).ok()?.reply().ok()?.atom)
    };
    let client_list = atom(b"_NET_CLIENT_LIST")?;
    let wm_pid = atom(b"_NET_WM_PID")?;
    let active = atom(b"_NET_ACTIVE_WINDOW")?;

    let windows: Vec<Window> = conn
        .get_property(false, root, client_list, AtomEnum::WINDOW, 0, u32::MAX)
        .ok()?
        .reply()
        .ok()?
        .value32()?
        .collect();
    let mut by_pid: HashMap<u32, Window> = HashMap::new();
    for w in windows {
        let owner = conn
            .get_property(false, w, wm_pid, AtomEnum::CARDINAL, 0, 1)
            .ok()
            .and_then(|c| c.reply().ok())
            .and_then(|r| r.value32().and_then(|mut v| v.next()));
        if let Some(p) = owner {
            by_pid.entry(p).or_insert(w);
        }
    }

    let mut current = pid;
    let window = loop {
        if let Some(w) = by_pid.get(&current) {
            break *w;
        }
        match parent_pid(current) {
            Some(p) if p > 1 && p != current => current = p,
            _ => return None,
        }
    };
    // Source 2 = pager: window managers honour it without focus-stealing checks.
    let event = ClientMessageEvent::new(32, window, active, [2, 0, 0, 0, 0]);
    conn.send_event(
        false,
        root,
        EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
        event,
    )
    .ok()?;
    conn.flush().ok()?;
    // Wait for the server to process the SendEvent before disconnecting:
    // closing right after the write could drop the request before the WM sees it.
    // The event is already sent; a failed round trip must not make `Abrir` fall
    // through to opening another terminal.
    let _ = x11rb::wrapper::ConnectionExt::sync(&conn);
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notifier::FakeNotifier;
    use std::os::unix::fs::PermissionsExt;

    /// A dir holding a fake clipboard tool `name` that saves its stdin to `<dir>/copied`.
    fn bin_with(tag: &str, name: Option<&str>) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sentinel-focus-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        if let Some(name) = name {
            write_tool(
                &dir,
                name,
                "#!/bin/sh\ncat > \"$(dirname \"$0\")/copied\"\n",
            );
        }
        dir
    }

    /// Writes `name` as an executable. Its stderr goes to `<dir>/stderr.log`, so
    /// a failure under load shows what the child said (B4 of the review).
    fn write_tool(dir: &Path, name: &str, body: &str) {
        let tool = dir.join(name);
        let script = format!(
            "#!/bin/sh\nexec 2>> \"$(dirname \"$0\")/stderr.log\"\n{}",
            body.trim_start_matches("#!/bin/sh\n")
        );
        std::fs::write(&tool, script).unwrap();
        std::fs::set_permissions(&tool, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// Everything the fake tools wrote to stderr, for a failing assertion.
    fn child_stderr(dir: &Path) -> String {
        std::fs::read_to_string(dir.join("stderr.log")).unwrap_or_default()
    }

    /// What the fake `orca` received and how it exited, for a failing assertion.
    fn cli_calls(dir: &Path) -> String {
        std::fs::read_to_string(dir.join("calls.log")).unwrap_or_default()
    }

    /// The diagnosis a failing "did the worktree open?" assertion carries: the
    /// CLI calls (argv and exit) and its stderr, both empty only if it never ran.
    fn cli_trace(dir: &Path) -> String {
        format!(
            "calls: {:?}; stderr: {:?}",
            cli_calls(dir),
            child_stderr(dir)
        )
    }

    fn env(display: Option<&str>, session_type: Option<&str>, path: &std::path::Path) -> FocusEnv {
        FocusEnv {
            display: display.map(String::from),
            session_type: session_type.map(String::from),
            path: Some(path.as_os_str().to_owned()),
            orca_cli: None,
            proc_root: ProcRoot::system(),
        }
    }

    fn env_with_cli(path: &Path, cli: Option<PathBuf>) -> FocusEnv {
        FocusEnv {
            orca_cli: cli,
            ..env(Some(":0"), Some("wayland"), path)
        }
    }

    fn target() -> Target {
        Target {
            id: "1f7801f3-701b-4bec-8e3c-f6da045d2370".into(),
            name: "alpha".into(),
            cwd: "/p/alpha & co".into(),
            claude: Some(ProcId {
                pid: std::process::id(),
                starttime: 0,
            }),
            agent: Agent::Claude,
            origin: None,
        }
    }

    async fn last_body(fake: &FakeNotifier) -> String {
        fake.shown().last().unwrap().1.body.clone()
    }

    /// A real directory to use as the session cwd.
    fn session_dir(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("sentinel-session-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn target_in(dir: &Path) -> Target {
        Target {
            cwd: dir.to_string_lossy().into_owned(),
            agent: Agent::Claude,
            claude: None,
            ..target()
        }
    }

    /// `target_in` with a `claude` the daemon verified, and an environment whose
    /// live check reads `proc_root`.
    fn target_with(
        dir: &Path,
        claude: Option<ProcId>,
        bin: &Path,
        proc_root: &ProcRoot,
    ) -> (Target, FocusEnv) {
        let mut env = env_with_cli(bin, None);
        env.proc_root = proc_root.clone();
        let target = Target {
            agent: Agent::Claude,
            claude,
            ..target_in(dir)
        };
        (target, env)
    }

    /// A fake Orca CLI: `worktree ps` lists one worktree, `worktree activate`
    /// records the selector and answers `ok: true`. It appends every call's
    /// argv and how it exited to `calls.log`, so a failing assertion can show
    /// what the CLI actually received instead of an empty stderr.
    fn fake_orca(dir: &Path, worktree_path: &str, worktree_id: &str) -> PathBuf {
        write_tool(
            dir,
            "orca",
            &format!(
                "#!/bin/sh\n\
                 printf 'argv:%s\\n' \"$*\" >> \"$(dirname \"$0\")/calls.log\"\n\
                 case \"$1 $2\" in\n\
                 'worktree ps') printf '%s' '{{\"ok\":true,\"result\":{{\"worktrees\":[{{\"worktreeId\":\"{worktree_id}\",\"path\":\"{worktree_path}\"}}]}}}}' ;;\n\
                 'worktree activate') printf '%s' \"$4\" > \"$(dirname \"$0\")/activated\"; printf '%s' '{{\"ok\":true,\"result\":{{\"activated\":true}}}}' ;;\n\
                 *) echo 'exit:1 unknown command' >> \"$(dirname \"$0\")/calls.log\"; exit 1 ;;\n\
                 esac\n\
                 echo 'exit:0' >> \"$(dirname \"$0\")/calls.log\"\n\
                 true\n"
            ),
        );
        dir.join("orca")
    }

    /// A fake terminal that records its argv.
    fn fake_terminal(dir: &Path) -> PathBuf {
        write_tool(
        dir,
        "gnome-terminal",
        "#!/bin/sh\nprintf '%s\\n' \"$@\" > \"$(dirname \"$0\")/terminal-argv.tmp\"\nmv \"$(dirname \"$0\")/terminal-argv.tmp\" \"$(dirname \"$0\")/terminal-argv\"\ntrue\n",
    );
        dir.join("gnome-terminal")
    }

    /// Waits briefly for a file a spawned tool writes after the call returns.
    fn wait_for_file(path: &Path) -> Option<String> {
        let started = std::time::Instant::now();
        while started.elapsed() < Duration::from_secs(2) {
            if let Ok(text) = std::fs::read_to_string(path) {
                if !text.is_empty() {
                    return Some(text);
                }
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        None
    }

    #[tokio::test]
    async fn orca_session_activates_the_worktree_without_notifying() {
        let bin = bin_with("orca-a", None);
        let session = session_dir("orca-a");
        let cli = fake_orca(&bin, &session.to_string_lossy(), "repo::/p/alpha");
        let fake = FakeNotifier::new();
        let out = open_session(&target_in(&session), &env_with_cli(&bin, Some(cli)), &fake).await;
        assert_eq!(out, FocusOutcome::Focused, "{}", cli_trace(&bin));
        // The file appears before the fake exits, so this never waits in the
        // normal case. If it is missing, the panic carries what the CLI received
        // and how it exited, plus its stderr: the 1-in-12 flake this assertion
        // was added for had neither, because the CLI never ran.
        assert_eq!(
            wait_for_file(&bin.join("activated")).unwrap_or_default(),
            "id:repo::/p/alpha",
            "{}",
            cli_trace(&bin)
        );
        assert!(fake.shown().is_empty(), "A must not notify");
        let _ = std::fs::remove_dir_all(&bin);
        let _ = std::fs::remove_dir_all(&session);
    }

    #[tokio::test]
    async fn session_outside_a_worktree_starts_a_resume_terminal() {
        let bin = bin_with("orca-c", None);
        let session = session_dir("orca-c");
        fake_terminal(&bin);
        // The Orca listing has no worktree that holds this cwd.
        fake_orca(&bin, "/elsewhere", "repo::/elsewhere");
        // The daemon verified a `claude` that has since exited: resume is allowed.
        let proc_root = crate::procinfo::fake::proc_tree("orca-c", &[]);
        let (mut target, mut env) = target_with(
            &session,
            Some(ProcId {
                pid: 4_000_003,
                starttime: 33,
            }),
            &bin,
            &proc_root,
        );
        env.orca_cli = Some(bin.join("orca"));
        target.claude = Some(ProcId {
            pid: 4_000_003,
            starttime: 33,
        });
        let fake = FakeNotifier::new();
        let out = open_session(&target, &env, &fake).await;
        assert_eq!(out, FocusOutcome::Terminal);
        let argv = wait_for_file(&bin.join("terminal-argv")).expect("terminal argv");
        assert!(
            argv.contains("claude --resume \"$2\""),
            "the shell script is wrong: {argv}"
        );
        assert!(argv.contains(&format!("--working-directory={}", session.display())));
        // The id travels as its own argument, never spliced into the script.
        assert!(
            argv.trim_end()
                .ends_with("1f7801f3-701b-4bec-8e3c-f6da045d2370"),
            "{argv}"
        );
        assert!(fake.shown().is_empty(), "C must not notify");
        let _ = std::fs::remove_dir_all(&bin);
        let _ = std::fs::remove_dir_all(&session);
        crate::procinfo::fake::drop_tree(&proc_root);
    }

    #[tokio::test]
    async fn unsafe_session_id_never_reaches_the_shell() {
        assert_eq!(
            resumable_id("1f7801f3-701b-4bec-8e3c-f6da045d2370"),
            Some("1f7801f3-701b-4bec-8e3c-f6da045d2370")
        );
        for bad in [
            "",
            "a b",
            "a'b",
            "a;rm -rf /",
            "a\"b",
            "a`id`",
            "a$(id)",
            "a\nb",
        ] {
            assert_eq!(resumable_id(bad), None, "{bad:?} must be rejected");
        }
        // A rejected id makes C fail and the honest fallback runs.
        let bin = bin_with("orca-bad", None);
        let session = session_dir("orca-bad");
        fake_terminal(&bin);
        let fake = FakeNotifier::new();
        let proc_root = crate::procinfo::fake::proc_tree("orca-bad", &[]);
        let (mut target, env) = target_with(
            &session,
            Some(ProcId {
                pid: 4_000_004,
                starttime: 44,
            }),
            &bin,
            &proc_root,
        );
        target.id = "a;rm -rf /".into();
        let out = open_session(&target, &env, &fake).await;
        assert_eq!(out, FocusOutcome::Shown);
        assert!(
            !bin.join("terminal-argv").exists(),
            "a terminal was started for an unsafe id; stderr: {}",
            child_stderr(&bin)
        );
        let _ = std::fs::remove_dir_all(&bin);
        let _ = std::fs::remove_dir_all(&session);
        crate::procinfo::fake::drop_tree(&proc_root);
    }

    #[tokio::test]
    async fn missing_terminal_and_missing_cwd_fall_back_to_the_notice() {
        let bin = bin_with("orca-none", None);
        let session = session_dir("orca-none");
        let fake = FakeNotifier::new();
        let out = open_session(&target_in(&session), &env_with_cli(&bin, None), &fake).await;
        assert_eq!(out, FocusOutcome::Shown);
        assert_eq!(
            last_body(&fake).await,
            format!(
                "Não sei se o Claude ainda está rodando, então não retomo a sessão. {}",
                session.display()
            )
        );
        let _ = std::fs::remove_dir_all(&bin);
        let _ = std::fs::remove_dir_all(&session);

        // A terminal exists, but the directory is gone: C fails, notice shown.
        let bin = bin_with("orca-gone", None);
        fake_terminal(&bin);
        let fake = FakeNotifier::new();
        let out = open_session(
            &target_in(Path::new("/nonexistent/sentinel/session")),
            &env_with_cli(&bin, None),
            &fake,
        )
        .await;
        assert_eq!(out, FocusOutcome::Shown);
        assert!(
            !bin.join("terminal-argv").exists(),
            "a terminal opened a missing directory"
        );
        let _ = std::fs::remove_dir_all(&bin);
    }

    /// The notice text of the `Copied` case, with the `&` escaped for markup.
    #[tokio::test]
    async fn fallback_copies_dir_or_shows_session_path() {
        // Wayland with wl-copy: copied, with a notice saying the session did not
        // open. No `claude` is known and no terminal is installed, so the resume
        // cannot win; the `&` reaches the notification escaped.
        let bin = bin_with("wl", Some("wl-copy"));
        let fake = FakeNotifier::new();
        let out = open_session(&target(), &env(Some(":0"), Some("wayland"), &bin), &fake).await;
        assert_eq!(out, FocusOutcome::Copied);
        assert_eq!(
            std::fs::read_to_string(bin.join("copied")).unwrap(),
            "/p/alpha & co"
        );
        assert_eq!(
            last_body(&fake).await,
            "Não achei o gnome-terminal para retomar a sessão. /p/alpha &amp; co"
        );
        assert_eq!(fake.shown().last().unwrap().1.title, "alpha");
        let _ = std::fs::remove_dir_all(&bin);

        // X11 without an identifiable window (no X server here), xclip present:
        // the same notice, also escaped.
        let bin = bin_with("x11", Some("xclip"));
        let fake = FakeNotifier::new();
        let out = open_session(&target(), &env(Some(":97"), Some("x11"), &bin), &fake).await;
        assert_eq!(out, FocusOutcome::Copied);
        assert_eq!(
            std::fs::read_to_string(bin.join("copied")).unwrap(),
            "/p/alpha & co"
        );
        assert_eq!(
            last_body(&fake).await,
            "Não achei o gnome-terminal para retomar a sessão. /p/alpha &amp; co"
        );
        let _ = std::fs::remove_dir_all(&bin);

        // No clipboard tool at all (no DISPLAY and no Wayland): "Sessão em <dir>".
        let bin = bin_with("noclip", None);
        for (display, kind) in [
            (Some(":0"), Some("wayland")),
            (Some(":97"), Some("x11")),
            (None, None),
        ] {
            let fake = FakeNotifier::new();
            let out = open_session(&target(), &env(display, kind, &bin), &fake).await;
            assert_eq!(out, FocusOutcome::Shown, "{display:?}/{kind:?}");
            assert_eq!(
                last_body(&fake).await,
                "Não achei o gnome-terminal para retomar a sessão. /p/alpha &amp; co",
                "{display:?}/{kind:?}"
            );
            assert_eq!(fake.shown().last().unwrap().1.title, "alpha");
        }
        let _ = std::fs::remove_dir_all(&bin);
    }

    #[test]
    fn the_screen_reader_is_told_apart_from_a_script() {
        let dir = bin_with("elf", None);
        let binary = dir.join("elf-orca");
        std::fs::write(&binary, b"\x7fELF\x02\x01\x01\x00rest").unwrap();
        let script = dir.join("script-orca");
        std::fs::write(&script, "#!/bin/sh\nexec orca-ide \"$@\"\n").unwrap();
        assert!(
            is_screen_reader(&binary),
            "an ELF binary is the screen reader"
        );
        assert!(!is_screen_reader(&script), "the CLI is a shell script");
        assert!(!is_screen_reader(&dir.join("missing")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn worktree_lookup_prefers_the_deepest_matching_path() {
        assert!(contains(Path::new("/a/b/c"), Path::new("/a/b")));
        assert!(contains(Path::new("/a/b"), Path::new("/a/b")));
        assert!(!contains(Path::new("/a/bc"), Path::new("/a/b")));
        assert!(!contains(Path::new("/a"), Path::new("/a/b")));
    }

    /// The flake the retry exists for, made deterministic: `execve` answers
    /// `ETXTBSY` while a writer holds the file, and succeeds once it closes. A
    /// sibling test thread writing a fixture leaves the same window: a `fork`
    /// in between inherits that write fd and the kernel refuses to execute the
    /// file. Without the retry the spawn fails and `Abrir` silently falls back
    /// to the notice (`Shown`), which is the flake with an empty stderr.
    #[test]
    fn a_spawn_retries_while_the_executable_is_being_written() {
        use std::io::Write;
        let bin = bin_with("orca-etxtbsy", None);
        let cli = write_tool_file(&bin, "orca", "#!/bin/sh\nexit 0\n");
        // Hold the file open for writing, like a concurrent fixture write, and
        // release it only after the spawn was already attempted once.
        let (opened, open_now) = std::sync::mpsc::channel();
        let writer = cli.clone();
        let holder = std::thread::spawn(move || {
            let mut f = std::fs::OpenOptions::new()
                .write(true)
                .open(&writer)
                .unwrap();
            let _ = f.write_all(b"");
            opened.send(()).unwrap();
            std::thread::sleep(Duration::from_millis(120));
            drop(f);
        });
        open_now.recv().unwrap();
        let mut command = Command::new(&cli);
        // With the fd open, the first attempts get ETXTBSY; the retry must wait
        // for the writer instead of returning an error.
        let mut child = spawn_retrying(&mut command)
            .expect("the retry must outlast a transient ETXTBSY, not give up");
        assert!(child.wait().unwrap().success());
        holder.join().unwrap();
        let _ = std::fs::remove_dir_all(&bin);
    }

    /// Writes an executable at `name` without the shell-stderr wrapper, so the
    /// test above controls the file itself.
    fn write_tool_file(dir: &Path, name: &str, body: &str) -> PathBuf {
        let tool = dir.join(name);
        std::fs::write(&tool, body).unwrap();
        std::fs::set_permissions(&tool, std::fs::Permissions::from_mode(0o755)).unwrap();
        tool
    }

    #[test]
    fn x11_path_skipped_on_wayland() {
        let p = Path::new("/nonexistent");
        assert!(!env(Some(":0"), Some("wayland"), p).x11());
        assert!(env(Some(":0"), Some("x11"), p).x11());
        assert!(env(Some(":0"), None, p).x11());
        assert!(!env(None, Some("x11"), p).x11());
        assert!(!env(Some(""), Some("x11"), p).x11());
    }

    #[test]
    fn only_gnome_terminal_counts_as_a_terminal() {
        // It does understand `--working-directory` and `--`; x-terminal-emulator
        // does not, so it never opens a resume (AD-028, debt 2).
        let bin = bin_with("term-pref", Some("x-terminal-emulator"));
        write_tool(&bin, "gnome-terminal", "#!/bin/sh\nexit 0\n");
        assert_eq!(
            env(Some(":0"), Some("wayland"), &bin).terminal(),
            Some(bin.join("gnome-terminal"))
        );
        let _ = std::fs::remove_dir_all(&bin);
        let bin = bin_with("term-alt", Some("x-terminal-emulator"));
        assert_eq!(env(Some(":0"), Some("wayland"), &bin).terminal(), None);
        let _ = std::fs::remove_dir_all(&bin);
    }

    /// A CLI that starts a background child inheriting stdout and then prints
    /// its JSON: the grandchild holds the pipe open, so a reader that waits for
    /// EOF never returns.
    fn fake_orca_with_lingering_child(dir: &Path) -> PathBuf {
        write_tool(
            dir,
            "orca",
            "#!/bin/sh\n\
             sleep 60 &\n\
             printf '%s' '{\"ok\":true,\"result\":{\"worktrees\":[]}}'\n",
        );
        dir.join("orca")
    }

    #[test]
    fn a_grandchild_holding_stdout_cannot_hang_the_cli() {
        let bin = bin_with("orca-lingering", None);
        let cli = fake_orca_with_lingering_child(&bin);
        let started = std::time::Instant::now();
        // A short limit keeps the test fast; the point is that it returns at all.
        let output = run_with_timeout_in(
            &cli,
            &["worktree", "ps", "--json"],
            Duration::from_millis(600),
        );
        let elapsed = started.elapsed();
        assert!(
            elapsed < Duration::from_secs(5),
            "run_with_timeout waited {elapsed:?}; the grandchild held the pipe"
        );
        // The CLI printed valid JSON, so a successful run returns it.
        assert!(
            output.is_some_and(|bytes| !bytes.is_empty()),
            "the printed JSON should reach the caller"
        );
        let _ = std::fs::remove_dir_all(&bin);
    }

    #[tokio::test]
    async fn open_returns_promptly_when_the_cli_lingers() {
        let bin = bin_with("orca-lingering-open", None);
        let cli = fake_orca_with_lingering_child(&bin);
        let session = session_dir("orca-lingering-open");
        let fake = FakeNotifier::new();
        let started = std::time::Instant::now();
        let out = tokio::time::timeout(
            Duration::from_secs(15),
            open_session(&target_in(&session), &env_with_cli(&bin, Some(cli)), &fake),
        )
        .await
        .expect("open_session hung on a lingering CLI");
        let _ = out;
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "open_session took {:?}",
            started.elapsed()
        );
        let _ = std::fs::remove_dir_all(&bin);
        let _ = std::fs::remove_dir_all(&session);
    }

    #[tokio::test]
    async fn a_live_claude_process_is_never_resumed_a_second_time() {
        let bin = bin_with("orca-live", None);
        let session = session_dir("orca-live");
        fake_terminal(&bin);
        // The verified `claude` is still in `/proc` with the stored starttime.
        let proc_root =
            crate::procinfo::fake::proc_tree("orca-live", &[(4_000_005, "claude", 1, 505)]);
        let fake = FakeNotifier::new();
        let (target, env) = target_with(
            &session,
            Some(ProcId {
                pid: 4_000_005,
                starttime: 505,
            }),
            &bin,
            &proc_root,
        );
        let out = open_session(&target, &env, &fake).await;
        assert_ne!(out, FocusOutcome::Terminal, "resumed a live session");
        assert!(
            !bin.join("terminal-argv").exists(),
            "a terminal was started for a live session; stderr: {}",
            child_stderr(&bin)
        );
        assert!(
            matches!(out, FocusOutcome::Copied | FocusOutcome::Shown),
            "expected the notice, got {out:?}"
        );
        let _ = std::fs::remove_dir_all(&bin);
        let _ = std::fs::remove_dir_all(&session);
        crate::procinfo::fake::drop_tree(&proc_root);
    }

    #[tokio::test]
    async fn a_gone_claude_process_may_be_resumed() {
        let bin = bin_with("orca-gone-claude", None);
        let session = session_dir("orca-gone-claude");
        fake_terminal(&bin);
        // The daemon verified pid 4_000_000 on arrival; by the click it is gone.
        let proc_root = crate::procinfo::fake::proc_tree("gone-claude", &[]);
        let (target, env) = target_with(
            &session,
            Some(ProcId {
                pid: 4_000_000,
                starttime: 123,
            }),
            &bin,
            &proc_root,
        );
        let fake = FakeNotifier::new();
        let out = open_session(&target, &env, &fake).await;
        assert_eq!(
            out,
            FocusOutcome::Terminal,
            "stderr: {}",
            child_stderr(&bin)
        );
        let _ = std::fs::remove_dir_all(&bin);
        let _ = std::fs::remove_dir_all(&session);
        crate::procinfo::fake::drop_tree(&proc_root);
    }

    /// The hook sent no `claude` (a chain without one): there is nothing to prove
    /// gone, so `Abrir` only shows the notice, never a second `claude --resume`.
    #[tokio::test]
    async fn a_session_without_a_known_claude_only_shows_the_notice() {
        let bin = bin_with("orca-no-claude", None);
        let session = session_dir("orca-no-claude");
        fake_terminal(&bin);
        let proc_root = crate::procinfo::fake::proc_tree("no-claude", &[]);
        let (target, env) = target_with(&session, None, &bin, &proc_root);
        let fake = FakeNotifier::new();
        let out = open_session(&target, &env, &fake).await;
        assert_ne!(
            out,
            FocusOutcome::Terminal,
            "resumed without a known claude"
        );
        assert!(
            !bin.join("terminal-argv").exists(),
            "a terminal was started without a known claude"
        );
        assert!(
            matches!(out, FocusOutcome::Shown | FocusOutcome::Copied),
            "expected the notice, got {out:?}"
        );
        assert_eq!(
            last_body(&fake).await,
            format!(
                "Não sei se o Claude ainda está rodando, então não retomo a sessão. {}",
                session.display()
            )
        );
        let _ = std::fs::remove_dir_all(&bin);
        let _ = std::fs::remove_dir_all(&session);
        crate::procinfo::fake::drop_tree(&proc_root);
    }

    /// The pair the daemon verified later shows another process under the same
    /// pid (a reused pid): it does not count as alive, so the resume is allowed.
    #[tokio::test]
    async fn a_reused_pid_is_not_a_live_claude() {
        let bin = bin_with("orca-reused", None);
        let session = session_dir("orca-reused");
        fake_terminal(&bin);
        // The stored pair says starttime 500; `/proc` now says 999 at the same pid.
        let proc_root =
            crate::procinfo::fake::proc_tree("reused", &[(4_000_001, "claude", 1, 999)]);
        let (target, env) = target_with(
            &session,
            Some(ProcId {
                pid: 4_000_001,
                starttime: 500,
            }),
            &bin,
            &proc_root,
        );
        let fake = FakeNotifier::new();
        let out = open_session(&target, &env, &fake).await;
        assert_eq!(
            out,
            FocusOutcome::Terminal,
            "a reused pid blocked the resume; stderr: {}",
            child_stderr(&bin)
        );
        let _ = std::fs::remove_dir_all(&bin);
        let _ = std::fs::remove_dir_all(&session);
        crate::procinfo::fake::drop_tree(&proc_root);
    }

    /// The stored pair still matches `/proc`: the same `claude` is alive, so no
    /// resume happens.
    #[tokio::test]
    async fn the_same_claude_still_alive_is_never_resumed() {
        let bin = bin_with("orca-same", None);
        let session = session_dir("orca-same");
        fake_terminal(&bin);
        let proc_root = crate::procinfo::fake::proc_tree("same", &[(4_000_002, "claude", 1, 700)]);
        let (target, env) = target_with(
            &session,
            Some(ProcId {
                pid: 4_000_002,
                starttime: 700,
            }),
            &bin,
            &proc_root,
        );
        let fake = FakeNotifier::new();
        let out = open_session(&target, &env, &fake).await;
        assert_ne!(out, FocusOutcome::Terminal, "resumed a live session");
        assert!(!bin.join("terminal-argv").exists());
        let _ = std::fs::remove_dir_all(&bin);
        let _ = std::fs::remove_dir_all(&session);
        crate::procinfo::fake::drop_tree(&proc_root);
    }

    #[test]
    fn orca_worktree_query_timeout_is_five_seconds() {
        assert_eq!(ORCA_TIMEOUT, Duration::from_secs(5));
    }

    /// The workspace query opens nothing, so a CLI past its limit leaves no
    /// process behind: not the CLI, not what it was waiting on (AD-068).
    #[test]
    fn a_workspace_query_past_its_limit_leaves_no_process_behind() {
        let bin = bin_with("orca-slow-show", None);
        write_tool(
            &bin,
            "orca",
            "#!/bin/sh\n\
             dir=$(dirname \"$0\")\n\
             echo $$ > \"$dir/cli.pid\"\n\
             sleep 3 &\n\
             echo $! > \"$dir/child.pid\"\n\
             wait\n\
             printf '%s' '{\"ok\":true,\"result\":{\"worktree\":{\"displayName\":\"tarde\"}}}'\n",
        );
        let name = orca::display_name_within(&bin.join("orca"), "w", Duration::from_millis(500));
        assert_eq!(name, None);
        let pid = |file: &str| -> i32 {
            std::fs::read_to_string(bin.join(file))
                .expect("the CLI wrote its pid")
                .trim()
                .parse()
                .unwrap()
        };
        // The CLI was waited for: not even a zombie is left.
        assert_eq!(process_state(pid("cli.pid")), None);
        // Its child dies with the group, well before its own 3 s end. It may stay
        // a zombie until whoever inherits it reaps it.
        let child = pid("child.pid");
        let started = std::time::Instant::now();
        while !matches!(process_state(child).as_deref(), None | Some("Z")) {
            assert!(
                started.elapsed() < Duration::from_secs(1),
                "the CLI's child is still running: {:?}",
                process_state(child)
            );
            std::thread::sleep(Duration::from_millis(10));
        }
        let _ = std::fs::remove_dir_all(&bin);
    }

    /// Cancel (the daemon's SIGINT/SIGTERM path) stops a hung workspace query
    /// and kills the CLI's process group well inside a second.
    #[test]
    fn a_cancelled_workspace_query_kills_the_process_group() {
        let bin = bin_with("orca-cancel-show", None);
        write_tool(
            &bin,
            "orca",
            "#!/bin/sh\n\
             dir=$(dirname \"$0\")\n\
             echo $$ > \"$dir/cli.pid\"\n\
             sleep 60 &\n\
             echo $! > \"$dir/child.pid\"\n\
             wait\n",
        );
        let cancel = Cancel::new();
        let flag = cancel.clone();
        let waiting = bin.clone();
        let canceller = std::thread::spawn(move || {
            let started = std::time::Instant::now();
            while !waiting.join("child.pid").exists() {
                assert!(
                    started.elapsed() < Duration::from_secs(3),
                    "the CLI did not start its child"
                );
                std::thread::sleep(Duration::from_millis(10));
            }
            flag.cancel();
        });
        let started = std::time::Instant::now();
        let name = orca::worktree_display_name_cancellable(&bin.join("orca"), "w", &cancel);
        let elapsed = started.elapsed();
        canceller.join().unwrap();
        assert_eq!(name, None);
        assert!(
            elapsed < Duration::from_secs(1),
            "the cancelled query took {elapsed:?}"
        );
        let pid = |file: &str| -> i32 {
            std::fs::read_to_string(bin.join(file))
                .expect("the CLI wrote its pid")
                .trim()
                .parse()
                .unwrap()
        };
        assert_eq!(process_state(pid("cli.pid")), None);
        let child = pid("child.pid");
        let started = std::time::Instant::now();
        while !matches!(process_state(child).as_deref(), None | Some("Z")) {
            assert!(
                started.elapsed() < Duration::from_secs(1),
                "the CLI's child is still running: {:?}",
                process_state(child)
            );
            std::thread::sleep(Duration::from_millis(10));
        }
        let _ = std::fs::remove_dir_all(&bin);
    }

    /// The grandchild that holds stdout must survive the call: the fix for the
    /// hang is to stop reading, not to kill the group.
    #[test]
    fn a_grandchild_holding_stdout_survives_the_cli() {
        let bin = bin_with("orca-survive", None);
        let cli = write_tool_child(&bin);
        let pid_file = bin.join("grandchild.pid");
        let started = std::time::Instant::now();
        let output =
            run_with_timeout_in(&cli, &[pid_file.to_str().unwrap()], Duration::from_secs(5));
        let elapsed = started.elapsed();
        assert!(
            elapsed < Duration::from_secs(5),
            "run_with_timeout waited {elapsed:?}"
        );
        assert!(
            output.is_some_and(|bytes| !bytes.is_empty()),
            "the printed JSON should reach the caller"
        );
        let pid: i32 = std::fs::read_to_string(&pid_file)
            .expect("the grandchild wrote its pid")
            .trim()
            .parse()
            .unwrap();
        // Still running some time after the parent returned. A killed process
        // can linger in `/proc` as a zombie (state `Z`) until reaped, so the
        // state is what proves it survived.
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(
            process_state(pid).as_deref(),
            Some("S"),
            "the grandchild was killed with the process group"
        );
        unsafe {
            libc_kill(pid, 9);
        }
        let _ = std::fs::remove_dir_all(&bin);
    }

    /// The single-letter state of `/proc/<pid>/stat`.
    fn process_state(pid: i32) -> Option<String> {
        let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
        let rest = &stat[stat.rfind(')')? + 1..];
        rest.split_whitespace().next().map(str::to_string)
    }

    extern "C" {
        #[link_name = "kill"]
        fn libc_kill(pid: i32, sig: i32) -> i32;
    }

    /// A CLI that records its background child's pid, then prints its JSON and
    /// exits; the child sleeps long enough to outlive the call.
    fn write_tool_child(dir: &Path) -> PathBuf {
        write_tool(
            dir,
            "orca",
            "#!/bin/sh\nsleep 60 &\necho $! > \"$1\"\nprintf '%s' '{\"ok\":true,\"result\":{\"worktrees\":[]}}'\n",
        );
        dir.join("orca")
    }

    #[tokio::test]
    async fn resume_uses_the_command_of_the_agent() {
        for (agent, expected) in [
            (Agent::Claude, "claude --resume \"$2\""),
            (Agent::Opencode, "opencode -s \"$2\""),
            (Agent::Cursor, "agent --resume \"$2\""),
        ] {
            let tag = format!("resume-{}", agent.wire());
            let bin = bin_with(&tag, None);
            fake_terminal(&bin);
            let session = session_dir(&tag);
            let target = Target {
                agent,
                ..target_in(&session)
            };
            assert!(
                resume_in_terminal(&bin.join("gnome-terminal"), &target),
                "{agent:?}"
            );
            let argv = wait_for_file(&bin.join("terminal-argv")).expect("terminal argv");
            assert!(argv.contains(expected), "{agent:?}: {argv}");
            assert!(
                argv.trim_end()
                    .ends_with("1f7801f3-701b-4bec-8e3c-f6da045d2370"),
                "{agent:?}: {argv}"
            );
            let _ = std::fs::remove_dir_all(&bin);
            let _ = std::fs::remove_dir_all(&session);
        }
    }

    #[tokio::test]
    async fn opencode_opens_the_worktree_of_the_directory_never_by_env_or_pid() {
        let bin = bin_with("opencode-wt", None);
        let session = session_dir("opencode-wt");
        let cli = fake_orca(&bin, &session.to_string_lossy(), "repo::/p/opencode");
        // A process with ORCA_WORKTREE_ID in its environment, standing in for
        // the shared opencode server: its env and pid must never decide.
        let mut child = Command::new("/bin/sh")
            .arg("-c")
            .arg("sleep 30")
            .env("ORCA_WORKTREE_ID", "env-should-not-win")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let pid = child.id();
        let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap();
        let rest = &stat[stat.rfind(')').unwrap() + 1..];
        let starttime = rest.split_whitespace().nth(19).unwrap().parse().unwrap();
        let target = Target {
            agent: Agent::Opencode,
            claude: Some(ProcId { pid, starttime }),
            ..target_in(&session)
        };
        let fake = FakeNotifier::new();
        let out = open_session(&target, &env_with_cli(&bin, Some(cli)), &fake).await;
        assert_eq!(out, FocusOutcome::Focused, "{}", cli_trace(&bin));
        assert_eq!(
            wait_for_file(&bin.join("activated")).unwrap_or_default(),
            "id:repo::/p/opencode"
        );
        assert!(fake.shown().is_empty());
        let _ = child.kill();
        let _ = child.wait();
        let _ = std::fs::remove_dir_all(&bin);
        let _ = std::fs::remove_dir_all(&session);
    }

    #[tokio::test]
    async fn opencode_outside_orca_shows_directory_and_command_without_a_terminal() {
        let bin = bin_with("opencode-out", None);
        let session = session_dir("opencode-out");
        fake_terminal(&bin);
        let cli = fake_orca(&bin, "/elsewhere", "repo::/elsewhere");
        let proc_root = crate::procinfo::fake::proc_tree("opencode-out", &[]);
        let target = Target {
            agent: Agent::Opencode,
            claude: Some(ProcId {
                pid: 4_000_005,
                starttime: 55,
            }),
            ..target_in(&session)
        };
        let fake = FakeNotifier::new();
        let mut env = env_with_cli(&bin, Some(cli));
        env.proc_root = proc_root.clone();
        let out = open_session(&target, &env, &fake).await;
        assert_eq!(out, FocusOutcome::Shown);
        assert!(
            !bin.join("terminal-argv").exists(),
            "a terminal was opened; stderr: {}",
            child_stderr(&bin)
        );
        let body = last_body(&fake).await;
        let command = Agent::Opencode.resume_command(&target.id).join(" ");
        assert!(body.contains(&session.display().to_string()), "{body}");
        assert!(body.contains(&command), "{body}");
        let _ = std::fs::remove_dir_all(&bin);
        let _ = std::fs::remove_dir_all(&session);
        crate::procinfo::fake::drop_tree(&proc_root);
    }

    #[tokio::test]
    async fn cursor_resume_is_agent_dash_dash_resume_in_the_session_cwd() {
        let bin = bin_with("cursor-resume", None);
        let session = session_dir("cursor-resume");
        fake_terminal(&bin);
        let proc_root = crate::procinfo::fake::proc_tree("cursor-resume", &[]);
        let mut env = env_with_cli(&bin, None);
        env.proc_root = proc_root.clone();
        let target = Target {
            agent: Agent::Cursor,
            claude: Some(ProcId {
                pid: 4_000_006,
                starttime: 66,
            }),
            ..target_in(&session)
        };
        let fake = FakeNotifier::new();
        let out = open_session(&target, &env, &fake).await;
        assert_eq!(out, FocusOutcome::Terminal);
        let argv = wait_for_file(&bin.join("terminal-argv")).expect("terminal argv");
        assert!(argv.contains("agent --resume \"$2\""), "{argv}");
        assert!(
            argv.contains(&format!("--working-directory={}", session.display())),
            "{argv}"
        );
        assert!(
            argv.trim_end()
                .ends_with("1f7801f3-701b-4bec-8e3c-f6da045d2370"),
            "{argv}"
        );
        assert!(fake.shown().is_empty());
        let _ = std::fs::remove_dir_all(&bin);
        let _ = std::fs::remove_dir_all(&session);
        crate::procinfo::fake::drop_tree(&proc_root);
    }

    fn fake_orca_that_shows(dir: &Path, worktree_id: &str) -> PathBuf {
        write_tool(
            dir,
            "orca",
            &format!(
                "#!/bin/sh\n\
                 printf 'arg:%s\\n' \"$@\" >> \"$(dirname \"$0\")/calls.log\"\n\
                 case \"$1 $2\" in\n\
                 'worktree show') printf '%s' '{{\"ok\":true,\"result\":{{\"worktree\":{{\"worktreeId\":\"{worktree_id}\",\"isArchived\":false}}}}}}' ;;\n\
                 'worktree activate') printf '%s' \"$4\" > \"$(dirname \"$0\")/activated\"; printf '%s' '{{\"ok\":true,\"result\":{{\"activated\":true}}}}' ;;\n\
                 'worktree ps') printf '%s' '{{\"ok\":true,\"result\":{{\"worktrees\":[]}}}}' ;;\n\
                 *) exit 1 ;;\n\
                 esac\n"
            ),
        );
        dir.join("orca")
    }

    #[tokio::test]
    async fn an_orca_session_never_focuses_x11_or_opens_a_terminal() {
        for (case, live) in [("live", true), ("dead", false)] {
            let bin = bin_with(&format!("orca-origin-{case}"), None);
            fake_terminal(&bin);
            let cli = fake_orca_that_shows(&bin, "repo::/origin");
            let session = session_dir(&format!("orca-origin-{case}"));
            let proc_root = if live {
                crate::procinfo::fake::proc_tree(
                    &format!("orca-origin-{case}"),
                    &[(4_000_030, "claude", 1, 333)],
                )
            } else {
                crate::procinfo::fake::proc_tree(&format!("orca-origin-{case}"), &[])
            };
            let claude = if live {
                Some(ProcId {
                    pid: 4_000_030,
                    starttime: 333,
                })
            } else {
                Some(ProcId {
                    pid: 4_000_031,
                    starttime: 444,
                })
            };
            let mut env = env_with_cli(&bin, Some(cli));
            env.proc_root = proc_root.clone();
            env.display = Some(":97".into());
            env.session_type = Some("x11".into());
            let target = Target {
                origin: Some(SessionOrigin {
                    kind: "orca".into(),
                    id: Some("repo::/origin".into()),
                    target: Some("1:2".into()),
                }),
                claude,
                ..target_in(&session)
            };
            let fake = FakeNotifier::new();
            let out = open_session(&target, &env, &fake).await;
            assert_eq!(out, FocusOutcome::Focused, "{case}: {}", cli_trace(&bin));
            assert!(fake.shown().is_empty(), "{case}: must not notify");
            assert!(
                !bin.join("terminal-argv").exists(),
                "{case}: opened a terminal"
            );
            assert_eq!(
                wait_for_file(&bin.join("activated")).unwrap_or_default(),
                "id:repo::/origin",
                "{case}"
            );
            assert!(
                !cli_calls(&bin).lines().any(|l| l == "arg:ps"),
                "{case}: {}",
                cli_trace(&bin)
            );
            let _ = std::fs::remove_dir_all(&bin);
            let _ = std::fs::remove_dir_all(&session);
            crate::procinfo::fake::drop_tree(&proc_root);
        }
    }

    #[tokio::test]
    async fn a_session_without_origin_follows_the_ad_028_order() {
        let bin = bin_with("orca-no-origin", None);
        let session = session_dir("orca-no-origin");
        fake_terminal(&bin);
        let cli = fake_orca(&bin, &session.to_string_lossy(), "repo::/old");
        let proc_root = crate::procinfo::fake::proc_tree("orca-no-origin-order", &[]);
        let (target, mut env) = target_with(
            &session,
            Some(ProcId {
                pid: 4_000_032,
                starttime: 555,
            }),
            &bin,
            &proc_root,
        );
        env.orca_cli = Some(cli);
        assert!(target.origin.is_none());
        let fake = FakeNotifier::new();
        let out = open_session(&target, &env, &fake).await;
        assert_eq!(out, FocusOutcome::Focused, "{}", cli_trace(&bin));
        assert_eq!(
            wait_for_file(&bin.join("activated")).unwrap_or_default(),
            "id:repo::/old"
        );
        assert!(
            !bin.join("terminal-argv").exists(),
            "a terminal opened before the worktree"
        );
        assert!(fake.shown().is_empty());
        let _ = std::fs::remove_dir_all(&bin);
        let _ = std::fs::remove_dir_all(&session);
        crate::procinfo::fake::drop_tree(&proc_root);
    }

    #[tokio::test]
    async fn a_session_without_origin_that_does_not_open_says_why() {
        // 1. The claude is alive, but X11 did not focus its window.
        let bin = bin_with("out-live", None);
        let session = session_dir("out-live");
        let proc_root =
            crate::procinfo::fake::proc_tree("out-live", &[(4_000_040, "claude", 1, 404)]);
        let (target, env) = target_with(
            &session,
            Some(ProcId {
                pid: 4_000_040,
                starttime: 404,
            }),
            &bin,
            &proc_root,
        );
        let fake = FakeNotifier::new();
        let out = open_session(&target, &env, &fake).await;
        assert_eq!(out, FocusOutcome::Shown);
        assert_eq!(
            last_body(&fake).await,
            format!(
                "O Claude ainda está rodando fora do Orca e o Sentinel não consegue focar essa janela. {}",
                session.display()
            )
        );
        let _ = std::fs::remove_dir_all(&bin);
        let _ = std::fs::remove_dir_all(&session);
        crate::procinfo::fake::drop_tree(&proc_root);

        // 2. No claude process is known.
        let bin = bin_with("out-unknown", None);
        let session = session_dir("out-unknown");
        let proc_root = crate::procinfo::fake::proc_tree("out-unknown", &[]);
        let (target, env) = target_with(&session, None, &bin, &proc_root);
        let fake = FakeNotifier::new();
        let out = open_session(&target, &env, &fake).await;
        assert_eq!(out, FocusOutcome::Shown);
        assert_eq!(
            last_body(&fake).await,
            format!(
                "Não sei se o Claude ainda está rodando, então não retomo a sessão. {}",
                session.display()
            )
        );
        let _ = std::fs::remove_dir_all(&bin);
        let _ = std::fs::remove_dir_all(&session);
        crate::procinfo::fake::drop_tree(&proc_root);

        // 3. The claude is known and dead, but there is no gnome-terminal.
        let bin = bin_with("out-noterm", None);
        let session = session_dir("out-noterm");
        let proc_root = crate::procinfo::fake::proc_tree("out-noterm", &[]);
        let (target, env) = target_with(
            &session,
            Some(ProcId {
                pid: 4_000_041,
                starttime: 405,
            }),
            &bin,
            &proc_root,
        );
        let fake = FakeNotifier::new();
        let out = open_session(&target, &env, &fake).await;
        assert_eq!(out, FocusOutcome::Shown);
        assert_eq!(
            last_body(&fake).await,
            format!(
                "Não achei o gnome-terminal para retomar a sessão. {}",
                session.display()
            )
        );
        let _ = std::fs::remove_dir_all(&bin);
        let _ = std::fs::remove_dir_all(&session);
        crate::procinfo::fake::drop_tree(&proc_root);

        // 4. The terminal exists, but it did not open the session.
        let bin = bin_with("out-termfail", None);
        fake_terminal(&bin);
        let proc_root = crate::procinfo::fake::proc_tree("out-termfail", &[]);
        let missing = Path::new("/nonexistent/sentinel/session");
        let (target, env) = target_with(
            missing,
            Some(ProcId {
                pid: 4_000_042,
                starttime: 406,
            }),
            &bin,
            &proc_root,
        );
        let fake = FakeNotifier::new();
        let out = open_session(&target, &env, &fake).await;
        assert_eq!(out, FocusOutcome::Shown);
        assert_eq!(
            last_body(&fake).await,
            "O terminal para retomar a sessão não abriu. /nonexistent/sentinel/session"
        );
        assert!(!bin.join("terminal-argv").exists());
        let _ = std::fs::remove_dir_all(&bin);
        crate::procinfo::fake::drop_tree(&proc_root);
    }

    #[tokio::test]
    async fn the_notice_still_copies_the_directory() {
        let bin = bin_with("out-copy", Some("wl-copy"));
        let session = session_dir("out-copy");
        let proc_root = crate::procinfo::fake::proc_tree("out-copy", &[]);
        let (target, env) = target_with(&session, None, &bin, &proc_root);
        let fake = FakeNotifier::new();
        let out = open_session(&target, &env, &fake).await;
        assert_eq!(out, FocusOutcome::Copied);
        assert_eq!(
            std::fs::read_to_string(bin.join("copied")).unwrap(),
            session.display().to_string()
        );
        assert_eq!(
            last_body(&fake).await,
            format!(
                "Não sei se o Claude ainda está rodando, então não retomo a sessão. {}",
                session.display()
            )
        );
        let _ = std::fs::remove_dir_all(&bin);
        let _ = std::fs::remove_dir_all(&session);
        crate::procinfo::fake::drop_tree(&proc_root);
    }

    #[tokio::test]
    async fn without_origin_a_nonzero_orca_exit_shows_the_notice_and_copies() {
        // `worktree ps` exits 1 even with a valid list: AD-028 treats it as a failure.
        let bin = bin_with("no-origin-ps-exit1", Some("wl-copy"));
        let session = session_dir("no-origin-ps-exit1");
        let cli = bin.join("orca");
        write_tool(
            &bin,
            "orca",
            &format!(
                "#!/bin/sh\n\
                 printf 'arg:%s\\n' \"$@\" >> \"$(dirname \"$0\")/calls.log\"\n\
                 case \"$1 $2\" in\n\
                 'worktree ps') printf '%s' '{{\"ok\":true,\"result\":{{\"worktrees\":[{{\"worktreeId\":\"repo::/p\",\"path\":\"{}\"}}]}}}}'; exit 1 ;;\n\
                 'worktree activate') printf '%s' \"$4\" > \"$(dirname \"$0\")/activated\"; printf '%s' '{{\"ok\":true,\"result\":{{\"activated\":true}}}}' ;;\n\
                 *) exit 1 ;;\n\
                 esac\n",
                session.display()
            ),
        );
        let fake = FakeNotifier::new();
        let out = open_session(&target_in(&session), &env_with_cli(&bin, Some(cli)), &fake).await;
        assert_eq!(out, FocusOutcome::Copied);
        assert_eq!(
            std::fs::read_to_string(bin.join("copied")).unwrap(),
            session.display().to_string()
        );
        assert_eq!(
            last_body(&fake).await,
            format!(
                "Não sei se o Claude ainda está rodando, então não retomo a sessão. {}",
                session.display()
            )
        );
        assert!(!bin.join("activated").exists());
        assert!(!cli_calls(&bin).lines().any(|l| l == "arg:activate"));
        let _ = std::fs::remove_dir_all(&bin);
        let _ = std::fs::remove_dir_all(&session);

        // `worktree activate` exits 1 even with ok:true: AD-028 treats it as a failure.
        let bin = bin_with("no-origin-activate-exit1", Some("wl-copy"));
        let session = session_dir("no-origin-activate-exit1");
        let cli = bin.join("orca");
        write_tool(
            &bin,
            "orca",
            &format!(
                "#!/bin/sh\n\
                 printf 'arg:%s\\n' \"$@\" >> \"$(dirname \"$0\")/calls.log\"\n\
                 case \"$1 $2\" in\n\
                 'worktree ps') printf '%s' '{{\"ok\":true,\"result\":{{\"worktrees\":[{{\"worktreeId\":\"repo::/p\",\"path\":\"{}\"}}]}}}}' ;;\n\
                 'worktree activate') printf '%s' \"$4\" > \"$(dirname \"$0\")/activated\"; printf '%s' '{{\"ok\":true,\"result\":{{\"activated\":true}}}}'; exit 1 ;;\n\
                 *) exit 1 ;;\n\
                 esac\n",
                session.display()
            ),
        );
        let fake = FakeNotifier::new();
        let out = open_session(&target_in(&session), &env_with_cli(&bin, Some(cli)), &fake).await;
        assert_eq!(out, FocusOutcome::Copied);
        assert_eq!(
            std::fs::read_to_string(bin.join("copied")).unwrap(),
            session.display().to_string()
        );
        assert_eq!(
            last_body(&fake).await,
            format!(
                "Não sei se o Claude ainda está rodando, então não retomo a sessão. {}",
                session.display()
            )
        );
        assert_eq!(
            std::fs::read_to_string(bin.join("activated")).unwrap(),
            "id:repo::/p"
        );
        assert!(cli_calls(&bin).lines().any(|l| l == "arg:activate"));
        let _ = std::fs::remove_dir_all(&bin);
        let _ = std::fs::remove_dir_all(&session);
    }

    /// A private X server on a free display, killed on drop.
    struct Xvfb(std::process::Child, String);

    impl Xvfb {
        /// `None` when Xvfb is not installed; tests skip instead of failing
        /// when run outside `dev/cargo` (whose image installs it).
        fn start() -> Option<Xvfb> {
            use std::io::BufRead;
            let mut child = match Command::new("Xvfb")
                .args(["-displayfd", "1", "-nolisten", "tcp"])
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
            {
                Ok(child) => child,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => return None,
                Err(error) => panic!("Xvfb: {error}"),
            };
            let mut number = String::new();
            std::io::BufReader::new(child.stdout.take().unwrap())
                .read_line(&mut number)
                .unwrap();
            assert!(!number.trim().is_empty(), "Xvfb did not start");
            Some(Xvfb(child, format!(":{}", number.trim())))
        }
    }

    impl Drop for Xvfb {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    /// The test is the window manager: every focus that reports success must
    /// have reached it, although `x11_focus` disconnects as soon as it returns.
    /// Requires Xvfb; run via `dev/cargo` if it is not installed.
    #[test]
    fn x11_focus_reaches_the_window_manager_60_times_out_of_60() {
        use x11rb::connection::Connection;
        use x11rb::protocol::xproto::{
            AtomEnum, ChangeWindowAttributesAux, ConnectionExt, EventMask, PropMode, WindowClass,
        };
        use x11rb::protocol::Event;
        use x11rb::wrapper::ConnectionExt as _;

        let Some(server) = Xvfb::start() else {
            eprintln!("skipping X11 focus test: Xvfb not found (run via dev/cargo)");
            return;
        };
        let (wm, screen) = x11rb::connect(Some(&server.1)).unwrap();
        let root = wm.setup().roots[screen].root;
        let atom = |name: &[u8]| wm.intern_atom(false, name).unwrap().reply().unwrap().atom;
        let active = atom(b"_NET_ACTIVE_WINDOW");
        let redirect = ChangeWindowAttributesAux::new()
            .event_mask(EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY);
        wm.change_window_attributes(root, &redirect).unwrap();
        let window = wm.generate_id().unwrap();
        wm.create_window(
            0,
            window,
            root,
            0,
            0,
            10,
            10,
            0,
            WindowClass::INPUT_OUTPUT,
            0,
            &Default::default(),
        )
        .unwrap();
        wm.change_property32(
            PropMode::REPLACE,
            window,
            atom(b"_NET_WM_PID"),
            AtomEnum::CARDINAL,
            &[std::process::id()],
        )
        .unwrap();
        wm.change_property32(
            PropMode::REPLACE,
            root,
            atom(b"_NET_CLIENT_LIST"),
            AtomEnum::WINDOW,
            &[window],
        )
        .unwrap();
        wm.sync().unwrap();

        let mut lost = Vec::new();
        for attempt in 1..=60 {
            assert!(x11_focus(&server.1, std::process::id()).is_some());
            let deadline = std::time::Instant::now() + Duration::from_millis(500);
            loop {
                match wm.poll_for_event().unwrap() {
                    Some(Event::ClientMessage(m)) if m.type_ == active && m.window == window => {
                        break
                    }
                    Some(_) => {}
                    None if std::time::Instant::now() < deadline => {
                        std::thread::sleep(Duration::from_millis(1))
                    }
                    None => {
                        lost.push(attempt);
                        break;
                    }
                }
            }
        }
        assert!(lost.is_empty(), "lost {} of 60: {lost:?}", lost.len());
    }

    /// The workspace query now kills the group it created also when the CLI
    /// exits successfully: a child the CLI left behind must not survive.
    #[test]
    fn a_successful_workspace_query_kills_the_group_it_created() {
        let bin = bin_with("orca-success-group", None);
        write_tool(
            &bin,
            "orca",
            "#!/bin/sh\n\
             dir=$(dirname \"$0\")\n\
             echo $$ > \"$dir/cli.pid\"\n\
             sleep 60 >/dev/null 2>&1 &\n\
             echo $! > \"$dir/child.pid\"\n\
             printf '%s' '{\"ok\":true,\"result\":{\"worktree\":{\"displayName\":\"pronto\"}}}'\n",
        );
        let name = orca::display_name_within(&bin.join("orca"), "w", Duration::from_secs(5));
        assert_eq!(name.as_deref(), Some("pronto"));
        let pid = |file: &str| -> i32 {
            std::fs::read_to_string(bin.join(file))
                .expect("the CLI wrote its pid")
                .trim()
                .parse()
                .unwrap()
        };
        assert_eq!(process_state(pid("cli.pid")), None);
        let child = pid("child.pid");
        let started = std::time::Instant::now();
        while !matches!(process_state(child).as_deref(), None | Some("Z")) {
            assert!(
                started.elapsed() < Duration::from_secs(1),
                "the CLI's child survived the successful query: {:?}",
                process_state(child)
            );
            std::thread::sleep(Duration::from_millis(10));
        }
        let _ = std::fs::remove_dir_all(&bin);
    }

    #[test]
    fn a_path_with_a_control_character_is_not_copied() {
        for dir in ["/p/a\nb", "/p/a\rb", "/p/a\tb", "/p/a\u{1b}b"] {
            // `true` would succeed for any path that reached it.
            assert!(!copy(Path::new("/bin/true"), &[], dir), "{dir:?}");
        }
    }
}
