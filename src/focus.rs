//! "Abrir sessão", best-effort (RF-17, AD-003): focus the session's window on
//! X11; otherwise hand the user the session directory.

use crate::notifier::Notifier;
use crate::protocol::{NotificationSpec, Urgency};
use crate::render::escape;
use std::collections::HashMap;
use std::ffi::OsString;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

/// The environment that decides the path, passed in so tests need no global env.
#[derive(Debug, Clone, Default)]
pub struct FocusEnv {
    pub display: Option<String>,
    pub session_type: Option<String>,
    pub path: Option<OsString>,
}

impl FocusEnv {
    pub fn from_process() -> FocusEnv {
        FocusEnv {
            display: std::env::var("DISPLAY").ok(),
            session_type: std::env::var("XDG_SESSION_TYPE").ok(),
            path: std::env::var_os("PATH"),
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

    /// `xdg-open` when it is on `PATH`; it hands a `claude://` link to the app.
    fn opener(&self) -> Option<PathBuf> {
        self.tool("xdg-open")
    }

    fn tool(&self, name: &str) -> Option<PathBuf> {
        std::env::split_paths(self.path.as_ref()?)
            .map(|dir| dir.join(name))
            .find(|p| is_executable(p))
    }
}

fn is_executable(p: &std::path::Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

/// The session to open.
#[derive(Debug, Clone)]
pub struct Target {
    /// Session id as the daemon knows it, used to build a Claude deep link.
    pub id: String,
    pub name: String,
    pub cwd: String,
    pub claude_pid: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusOutcome {
    /// The terminal window was activated (X11).
    Focused,
    /// The Claude app was asked to open this session (`claude://` deep link).
    Opened,
    /// The directory went to the clipboard, and the notice says the window
    /// could not be opened.
    Copied,
    /// "Sessão em <dir>" shown.
    Shown,
}

/// Claude Desktop's own session ids. It resolves `claude://code/needs-input`
/// against its session table by id, so only these shapes can be handed over;
/// for anything else the link would merely open the app's home.
fn claude_session_id(id: &str) -> Option<&str> {
    let local = id
        .strip_prefix("local_")
        .is_some_and(|rest| !rest.is_empty() && rest.len() <= 64)
        && id
            .strip_prefix("local_")
            .is_some_and(|rest| rest.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'));
    let cse = id.strip_prefix("cse_").is_some_and(|rest| {
        !rest.is_empty()
            && rest
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    });
    (local || cse).then_some(id)
}

pub async fn open_session(
    target: &Target,
    env: &FocusEnv,
    notifier: &dyn Notifier,
) -> FocusOutcome {
    if env.x11() {
        if let (Some(display), Some(pid)) = (env.display.clone(), target.claude_pid) {
            let focused = tokio::task::spawn_blocking(move || x11_focus(&display, pid).is_some())
                .await
                .unwrap_or(false);
            if focused {
                return FocusOutcome::Focused;
            }
        }
    }
    // Wayland gives no way to focus another application's window. When the
    // session id is one Claude Desktop knows, its URL scheme asks the app to
    // open that session, which also raises its window.
    if let (Some(id), Some(opener)) = (claude_session_id(&target.id), env.opener()) {
        let url = format!("claude://code/needs-input?session={id}");
        let opened = tokio::task::spawn_blocking(move || open_url(&opener, &url))
            .await
            .unwrap_or(false);
        if opened {
            return FocusOutcome::Opened;
        }
    }
    let copied = match env.clipboard() {
        Some((tool, args)) => {
            let dir = target.cwd.clone();
            tokio::task::spawn_blocking(move || copy(&tool, args, &dir))
                .await
                .unwrap_or(false)
        }
        None => false,
    };
    let (body, outcome) = if copied {
        (
            format!(
                "Não foi possível abrir a janela do Claude; diretório copiado: {}",
                target.cwd
            ),
            FocusOutcome::Copied,
        )
    } else {
        (format!("Sessão em {}", target.cwd), FocusOutcome::Shown)
    };
    let _ = notifier
        .show(NotificationSpec {
            title: escape(&target.name),
            body: escape(&body),
            actions: Vec::new(),
            urgency: Urgency::Normal,
            replaces_id: None,
        })
        .await;
    outcome
}

/// Hands `url` to the desktop's default handler.
fn open_url(opener: &std::path::Path, url: &str) -> bool {
    Command::new(opener)
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// Pipes `dir` into the clipboard tool; true when it exits successfully.
fn copy(tool: &std::path::Path, args: &[&str], dir: &str) -> bool {
    let Ok(mut child) = Command::new(tool)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    else {
        return false;
    };
    let wrote = child
        .stdin
        .take()
        .is_some_and(|mut s| s.write_all(dir.as_bytes()).is_ok());
    child.wait().is_ok_and(|s| s.success()) && wrote
}

/// Parent pid from `/proc/<pid>/stat`.
fn parent_pid(pid: u32) -> Option<u32> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    // The command name may hold spaces and parens; fields resume after the last ')'.
    let rest = &stat[stat.rfind(')')? + 1..];
    rest.split_whitespace().nth(1)?.parse().ok()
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
            let tool = dir.join(name);
            std::fs::write(&tool, "#!/bin/sh\ncat > \"$(dirname \"$0\")/copied\"\n").unwrap();
            std::fs::set_permissions(&tool, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        dir
    }

    fn env(display: Option<&str>, session_type: Option<&str>, path: &std::path::Path) -> FocusEnv {
        FocusEnv {
            display: display.map(String::from),
            session_type: session_type.map(String::from),
            path: Some(path.as_os_str().to_owned()),
        }
    }

    fn target() -> Target {
        Target {
            id: "1f7801f3-701b-4bec-8e3c-f6da045d2370".into(),
            name: "alpha".into(),
            cwd: "/p/alpha & co".into(),
            claude_pid: Some(std::process::id()),
        }
    }

    async fn last_body(fake: &FakeNotifier) -> String {
        fake.shown().last().unwrap().1.body.clone()
    }

    /// A fake `xdg-open` that records the URL it was asked to open.
    fn bin_with_opener(tag: &str, name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sentinel-open-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let tool = dir.join(name);
        std::fs::write(
            &tool,
            "#!/bin/sh\nprintf '%s' \"$1\" > \"$(dirname \"$0\")/opened\"\n",
        )
        .unwrap();
        std::fs::set_permissions(&tool, std::fs::Permissions::from_mode(0o755)).unwrap();
        dir
    }

    fn target_with_id(id: &str) -> Target {
        Target {
            id: id.into(),
            ..target()
        }
    }

    #[tokio::test]
    async fn wayland_opens_the_claude_deep_link_for_a_claude_session_id() {
        let bin = bin_with_opener("wl-open", "xdg-open");
        let fake = FakeNotifier::new();
        let id = "cse_abc-123";
        let out = open_session(
            &target_with_id(id),
            &env(Some(":0"), Some("wayland"), &bin),
            &fake,
        )
        .await;
        assert_eq!(out, FocusOutcome::Opened);
        assert_eq!(
            std::fs::read_to_string(bin.join("opened")).unwrap(),
            format!("claude://code/needs-input?session={id}")
        );
        assert!(
            fake.shown().is_empty(),
            "opening the app should not also notify"
        );
        let _ = std::fs::remove_dir_all(&bin);
    }

    #[tokio::test]
    async fn wayland_does_not_build_a_deep_link_from_an_arbitrary_session_id() {
        // A raw UUID is not one of Claude's session ids, so the link would only
        // land on the Claude home; the honest fallback is used instead.
        let bin = bin_with_opener("wl-open-uuid", "xdg-open");
        let fake = FakeNotifier::new();
        let id = "1f7801f3-701b-4bec-8e3c-f6da045d2370";
        let out = open_session(
            &target_with_id(id),
            &env(Some(":0"), Some("wayland"), &bin),
            &fake,
        )
        .await;
        assert_eq!(out, FocusOutcome::Shown);
        assert!(
            !bin.join("opened").exists(),
            "opened an unexpected deep link"
        );
        assert_eq!(last_body(&fake).await, "Sessão em /p/alpha &amp; co");
        let _ = std::fs::remove_dir_all(&bin);
    }

    #[tokio::test]
    async fn fallback_copies_dir_or_shows_session_path() {
        // Wayland with wl-copy: copied, with a notice saying the window did not open.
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
            "Não foi possível abrir a janela do Claude; diretório copiado: /p/alpha &amp; co"
        );
        let _ = std::fs::remove_dir_all(&bin);

        // X11 without an identifiable window (no X server here), xclip present.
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
            "Não foi possível abrir a janela do Claude; diretório copiado: /p/alpha &amp; co"
        );
        let _ = std::fs::remove_dir_all(&bin);

        // No clipboard tool: "Sessão em <dir>".
        let bin = bin_with("none", None);
        for (display, kind) in [
            (Some(":0"), Some("wayland")),
            (Some(":97"), Some("x11")),
            (None, None),
        ] {
            let fake = FakeNotifier::new();
            let out = open_session(&target(), &env(display, kind, &bin), &fake).await;
            assert_eq!(out, FocusOutcome::Shown, "{kind:?}");
            assert_eq!(last_body(&fake).await, "Sessão em /p/alpha &amp; co");
            assert_eq!(fake.shown().last().unwrap().1.title, "alpha");
        }
        let _ = std::fs::remove_dir_all(&bin);
    }

    #[test]
    fn x11_path_skipped_on_wayland() {
        let p = std::path::Path::new("/nonexistent");
        assert!(!env(Some(":0"), Some("wayland"), p).x11());
        assert!(env(Some(":0"), Some("x11"), p).x11());
        assert!(env(Some(":0"), None, p).x11());
        assert!(!env(None, Some("x11"), p).x11());
        assert!(!env(Some(""), Some("x11"), p).x11());
    }
}
