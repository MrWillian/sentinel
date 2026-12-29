//! The `Abrir` rule for a session whose origin is Orca (AD-048).

use super::{
    contains, copy, run_with_timeout_any, run_with_timeout_in_status, Cancel, FocusEnv,
    FocusOutcome, OnTimeout, Target, ORCA_TIMEOUT,
};
use crate::notifier::Notifier;
use crate::protocol::{NotificationSpec, SessionOrigin, Urgency};
use crate::render::escape;
use std::path::Path;
use std::time::Duration;

/// The fixed notice texts of ABR-40 to ABR-45.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Reason {
    Gone,
    NoCli,
    Unresponsive,
    Refused,
    NoWorktree,
    ClaudeRunning,
    ClaudeUnknown,
    NoTerminal,
    TerminalFailed,
}

impl Reason {
    pub(super) fn text(&self) -> &'static str {
        match self {
            Reason::Gone => "O worktree desta sessão não existe mais no Orca.",
            Reason::NoCli => "Não achei o CLI do Orca.",
            Reason::Unresponsive => "O Orca não respondeu.",
            Reason::Refused => "O Orca recusou abrir o worktree.",
            Reason::NoWorktree => "Não achei o worktree desta sessão no Orca.",
            Reason::ClaudeRunning => {
                "O Claude ainda está rodando fora do Orca e o Sentinel não consegue focar essa janela."
            }
            Reason::ClaudeUnknown => {
                "Não sei se o Claude ainda está rodando, então não retomo a sessão."
            }
            Reason::NoTerminal => "Não achei o gnome-terminal para retomar a sessão.",
            Reason::TerminalFailed => "O terminal para retomar a sessão não abriu.",
        }
    }

    pub(super) fn notice(&self, dir: &str) -> String {
        format!("{} {dir}", self.text())
    }
}

/// An id safe to send to the Orca CLI as one argument after `id:`.
pub(super) fn valid_worktree_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 512 && !id.chars().any(|c| c.is_control())
}

/// `result.worktree.displayName` of `worktree show`. `None` for an unusable id,
/// a CLI that did not answer in time, or a reply without the name. The lookup
/// stops when `cancel` is set, killing the child's process group too; the
/// daemon sets the flag on shutdown.
pub(crate) fn worktree_display_name_cancellable(
    cli: &Path,
    id: &str,
    cancel: &Cancel,
) -> Option<String> {
    display_name_within_cancel(cli, id, ORCA_TIMEOUT, Some(cancel))
}

/// [`worktree_display_name_cancellable`] with the time limit given. A CLI that
/// passes it is killed with everything it spawned.
#[cfg(test)]
pub(super) fn display_name_within(cli: &Path, id: &str, limit: Duration) -> Option<String> {
    display_name_within_cancel(cli, id, limit, None)
}

fn display_name_within_cancel(
    cli: &Path,
    id: &str,
    limit: Duration,
    cancel: Option<&Cancel>,
) -> Option<String> {
    if !valid_worktree_id(id) {
        return None;
    }
    let selector = format!("id:{id}");
    let (_, output) = run_with_timeout_in_status(
        cli,
        &["worktree", "show", "--worktree", &selector, "--json"],
        limit,
        OnTimeout::KillGroup,
        cancel,
    )?;
    let json: serde_json::Value = serde_json::from_slice(&output).ok()?;
    if json.get("ok").and_then(|ok| ok.as_bool()) != Some(true) {
        return None;
    }
    let name = json.pointer("/result/worktree/displayName")?.as_str()?;
    Some(name.to_string())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Probe {
    Exists,
    Gone,
    Unavailable,
}

/// `worktree show` tells an existing worktree from a gone/archived one and
/// from a CLI that did not answer.
pub(super) fn probe_worktree(cli: &Path, id: &str) -> Probe {
    let selector = format!("id:{id}");
    let Some(output) = run_with_timeout_any(
        cli,
        &["worktree", "show", "--worktree", &selector, "--json"],
    ) else {
        return Probe::Unavailable;
    };
    let Ok(json) = serde_json::from_slice::<serde_json::Value>(&output) else {
        return Probe::Unavailable;
    };
    let archived = worktree_is_archived(&json);
    if json.get("ok").and_then(|ok| ok.as_bool()) == Some(true) {
        if archived {
            Probe::Gone
        } else {
            Probe::Exists
        }
    } else if json.pointer("/error/code").and_then(|c| c.as_str()) == Some("selector_not_found")
        || archived
    {
        Probe::Gone
    } else {
        Probe::Unavailable
    }
}

fn worktree_is_archived(json: &serde_json::Value) -> bool {
    [
        "/result/worktree/isArchived",
        "/result/isArchived",
        "/worktree/isArchived",
    ]
    .iter()
    .any(|path| json.pointer(path).and_then(|v| v.as_bool()) == Some(true))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Activation {
    Ok,
    Refused,
    Unavailable,
}

/// `worktree activate` with the three outcomes the notice needs.
pub(super) fn activate_worktree(cli: &Path, id: &str) -> Activation {
    let selector = format!("id:{id}");
    let Some(output) = run_with_timeout_any(
        cli,
        &["worktree", "activate", "--worktree", &selector, "--json"],
    ) else {
        return Activation::Unavailable;
    };
    let Ok(json) = serde_json::from_slice::<serde_json::Value>(&output) else {
        return Activation::Unavailable;
    };
    match json.get("ok").and_then(|ok| ok.as_bool()) {
        Some(true) => Activation::Ok,
        Some(false) => Activation::Refused,
        None => Activation::Unavailable,
    }
}

/// Finds the terminal whose `tabId:leafId` is `target` and asks Orca to show it
/// (ABR-20). A missing terminal does nothing more (ABR-21).
fn switch_terminal(cli: &Path, id: &str, target: &str) -> bool {
    let selector = format!("id:{id}");
    let Some(output) = run_with_timeout_any(
        cli,
        &["terminal", "list", "--worktree", &selector, "--json"],
    ) else {
        return false;
    };
    let Ok(json) = serde_json::from_slice::<serde_json::Value>(&output) else {
        return false;
    };
    if json.get("ok").and_then(|ok| ok.as_bool()) != Some(true) {
        return false;
    }
    let Some(terminals) = json.pointer("/result/terminals").and_then(|t| t.as_array()) else {
        return false;
    };
    let mut handle = None;
    for terminal in terminals {
        let Some(tab) = terminal.get("tabId").and_then(|v| v.as_str()) else {
            continue;
        };
        let Some(leaf) = terminal.get("leafId").and_then(|v| v.as_str()) else {
            continue;
        };
        if format!("{tab}:{leaf}") != target {
            continue;
        }
        let Some(found) = terminal.get("handle").and_then(|v| v.as_str()) else {
            continue;
        };
        handle = Some(found.to_string());
        break;
    }
    let Some(handle) = handle else {
        return false;
    };
    let Some(output) = run_with_timeout_any(
        cli,
        &["terminal", "switch", "--terminal", &handle, "--json"],
    ) else {
        return false;
    };
    serde_json::from_slice::<serde_json::Value>(&output)
        .ok()
        .and_then(|json| json.get("ok").and_then(|ok| ok.as_bool()))
        == Some(true)
}

enum Lookup {
    Found(String),
    Missing,
    Unavailable,
}

/// `worktree ps --json`, telling "no worktree contains the directory" from a
/// CLI that did not answer (ABR-12, ABR-44, edge ABR-42).
fn lookup_worktree(cli: &Path, cwd: &str) -> Lookup {
    let Some(output) = run_with_timeout_any(cli, &["worktree", "ps", "--json"]) else {
        return Lookup::Unavailable;
    };
    let Ok(listing) = serde_json::from_slice::<serde_json::Value>(&output) else {
        return Lookup::Unavailable;
    };
    if listing.get("ok").and_then(|ok| ok.as_bool()) != Some(true) {
        return Lookup::Unavailable;
    }
    let Some(worktrees) = listing
        .pointer("/result/worktrees")
        .and_then(|w| w.as_array())
    else {
        return Lookup::Unavailable;
    };
    let cwd = Path::new(cwd);
    let mut best: Option<(usize, String)> = None;
    for worktree in worktrees {
        let Some(path) = worktree.get("path").and_then(|v| v.as_str()) else {
            continue;
        };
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
    match best {
        Some((_, id)) => Lookup::Found(id),
        None => Lookup::Missing,
    }
}

pub(super) async fn open_orca(
    origin: &SessionOrigin,
    target: &Target,
    env: &FocusEnv,
    notifier: &dyn Notifier,
) -> FocusOutcome {
    let Some(cli) = env.orca_cli.clone() else {
        return notify_failure(Reason::NoCli, target, env, notifier).await;
    };
    let worktree_id = match origin.id.as_deref() {
        Some(id) if valid_worktree_id(id) => id.to_string(),
        Some(_) => return notify_failure(Reason::NoWorktree, target, env, notifier).await,
        None => {
            let cli = cli.clone();
            let cwd = target.cwd.clone();
            let lookup = tokio::task::spawn_blocking(move || lookup_worktree(&cli, &cwd))
                .await
                .unwrap_or(Lookup::Unavailable);
            match lookup {
                Lookup::Found(id) => id,
                Lookup::Missing => {
                    return notify_failure(Reason::NoWorktree, target, env, notifier).await;
                }
                Lookup::Unavailable => {
                    return notify_failure(Reason::Unresponsive, target, env, notifier).await;
                }
            }
        }
    };
    let probe = {
        let cli = cli.clone();
        let id = worktree_id.clone();
        tokio::task::spawn_blocking(move || probe_worktree(&cli, &id))
            .await
            .unwrap_or(Probe::Unavailable)
    };
    match probe {
        Probe::Exists => {}
        Probe::Gone => return notify_failure(Reason::Gone, target, env, notifier).await,
        Probe::Unavailable => {
            return notify_failure(Reason::Unresponsive, target, env, notifier).await;
        }
    }
    let activation = {
        let cli = cli.clone();
        let id = worktree_id.clone();
        tokio::task::spawn_blocking(move || activate_worktree(&cli, &id))
            .await
            .unwrap_or(Activation::Unavailable)
    };
    match activation {
        Activation::Ok => {
            if let (Some(pane), Some(proc_id)) = (origin.target.as_deref(), target.claude) {
                if env.proc_root.is_live_agent(proc_id, target.agent) {
                    let cli = cli.clone();
                    let id = worktree_id.clone();
                    let pane = pane.to_string();
                    let _ = tokio::task::spawn_blocking(move || switch_terminal(&cli, &id, &pane))
                        .await;
                }
            }
            FocusOutcome::Focused
        }
        Activation::Refused => notify_failure(Reason::Refused, target, env, notifier).await,
        Activation::Unavailable => {
            notify_failure(Reason::Unresponsive, target, env, notifier).await
        }
    }
}

/// Shows the reason plus the directory, keeping the clipboard copy (ABR-46).
pub(super) async fn notify_failure(
    reason: Reason,
    target: &Target,
    env: &FocusEnv,
    notifier: &dyn Notifier,
) -> FocusOutcome {
    let copied = match env.clipboard() {
        Some((tool, args)) => {
            let dir = target.cwd.clone();
            tokio::task::spawn_blocking(move || copy(&tool, args, &dir))
                .await
                .unwrap_or(false)
        }
        None => false,
    };
    let body = reason.notice(&target.cwd);
    let _ = notifier
        .show(NotificationSpec {
            title: escape(&target.name),
            body: escape(&body),
            actions: Vec::new(),
            urgency: Urgency::Normal,
            replaces_id: None,
        })
        .await;
    if copied {
        FocusOutcome::Copied
    } else {
        FocusOutcome::Shown
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::Agent;
    use crate::notifier::FakeNotifier;
    use crate::procinfo::{ProcId, ProcRoot};
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;

    fn bin_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sentinel-orca-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_tool(dir: &std::path::Path, name: &str, body: &str) -> PathBuf {
        let tool = dir.join(name);
        std::fs::write(&tool, body).unwrap();
        std::fs::set_permissions(&tool, std::fs::Permissions::from_mode(0o755)).unwrap();
        tool
    }

    fn cli_that_prints(dir: &std::path::Path, response: &str, exit: i32) -> PathBuf {
        write_tool(
            dir,
            "orca",
            &format!("#!/bin/sh\nprintf '%s' '{response}'\nexit {exit}\n"),
        )
    }

    fn fake_orca(dir: &std::path::Path, case_body: &str) -> PathBuf {
        write_tool(
            dir,
            "orca",
            &format!(
                "#!/bin/sh\nprintf 'arg:%s\\n' \"$@\" >> \"$(dirname \"$0\")/calls.log\"\n{case_body}\n"
            ),
        )
    }

    fn success_cli_body() -> &'static str {
        r#"case "$1 $2" in
 'worktree show') printf '%s' '{"ok":true,"result":{"worktree":{"worktreeId":"repo::/p","isArchived":false}}}' ;;
 'worktree activate') printf '%s' "$4" > "$(dirname "$0")/activated"; printf '%s' '{"ok":true,"result":{"activated":true}}' ;;
 'worktree ps') printf '%s' '{"ok":true,"result":{"worktrees":[]}}' ;;
 *) exit 1 ;;
esac"#
    }

    fn fake_terminal(dir: &std::path::Path) -> PathBuf {
        write_tool(
            dir,
            "gnome-terminal",
            "#!/bin/sh\nprintf '%s\\n' \"$@\" > \"$(dirname \"$0\")/terminal-argv\"\ntrue\n",
        )
    }

    fn env_for(bin: &std::path::Path, cli: Option<PathBuf>) -> FocusEnv {
        FocusEnv {
            display: None,
            session_type: None,
            path: Some(bin.as_os_str().to_owned()),
            orca_cli: cli,
            proc_root: ProcRoot::system(),
        }
    }

    fn target(cwd: &str) -> Target {
        Target {
            id: "s1".into(),
            name: "alpha".into(),
            cwd: cwd.into(),
            claude: None,
            agent: Agent::Claude,
            origin: None,
        }
    }

    fn orca_origin(id: Option<&str>) -> SessionOrigin {
        SessionOrigin {
            kind: "orca".into(),
            id: id.map(String::from),
            target: None,
        }
    }

    fn calls_of(dir: &std::path::Path) -> Vec<String> {
        std::fs::read_to_string(dir.join("calls.log"))
            .unwrap_or_default()
            .lines()
            .map(String::from)
            .collect()
    }

    async fn last_body(fake: &FakeNotifier) -> String {
        fake.shown().last().unwrap().1.body.clone()
    }

    #[test]
    fn reason_texts_are_the_approved_ones() {
        let texts = [
            (Reason::Gone, "O worktree desta sessão não existe mais no Orca."),
            (Reason::NoCli, "Não achei o CLI do Orca."),
            (Reason::Unresponsive, "O Orca não respondeu."),
            (Reason::Refused, "O Orca recusou abrir o worktree."),
            (
                Reason::NoWorktree,
                "Não achei o worktree desta sessão no Orca.",
            ),
            (
                Reason::ClaudeRunning,
                "O Claude ainda está rodando fora do Orca e o Sentinel não consegue focar essa janela.",
            ),
            (
                Reason::ClaudeUnknown,
                "Não sei se o Claude ainda está rodando, então não retomo a sessão.",
            ),
            (
                Reason::NoTerminal,
                "Não achei o gnome-terminal para retomar a sessão.",
            ),
            (
                Reason::TerminalFailed,
                "O terminal para retomar a sessão não abriu.",
            ),
        ];
        for (reason, text) in texts {
            assert_eq!(reason.text(), text, "{reason:?}");
            assert_eq!(reason.notice("/p/sessao"), format!("{text} /p/sessao"));
        }
    }

    #[tokio::test]
    async fn a_worktree_id_with_a_control_character_is_not_valid() {
        assert!(valid_worktree_id("repo::/p/alpha"));
        assert!(valid_worktree_id("-starts-with-dash"));
        assert!(!valid_worktree_id(""));
        assert!(!valid_worktree_id("a\nb"));
        assert!(!valid_worktree_id("a\u{0}b"));
        assert!(!valid_worktree_id(&"a".repeat(513)));

        let bin = bin_dir("bad-id");
        let cli = fake_orca(&bin, success_cli_body());
        let fake = FakeNotifier::new();
        let out = open_orca(
            &orca_origin(Some("bad\nid")),
            &target("/p/alpha"),
            &env_for(&bin, Some(cli)),
            &fake,
        )
        .await;
        assert_eq!(out, FocusOutcome::Shown);
        assert_eq!(
            last_body(&fake).await,
            "Não achei o worktree desta sessão no Orca. /p/alpha"
        );
        assert!(!bin.join("calls.log").exists());
        let _ = std::fs::remove_dir_all(&bin);
    }

    #[test]
    fn show_tells_exists_gone_and_unavailable_apart() {
        let cases = [
            (
                "exists",
                r#"{"ok":true,"result":{"worktree":{"worktreeId":"repo::/p","isArchived":false}}}"#,
                0,
                Probe::Exists,
            ),
            (
                "missing",
                r#"{"ok":false,"error":{"code":"selector_not_found"}}"#,
                1,
                Probe::Gone,
            ),
            (
                "archived",
                r#"{"ok":true,"result":{"worktree":{"worktreeId":"repo::/p","isArchived":true}}}"#,
                0,
                Probe::Gone,
            ),
            ("no-answer", "", 1, Probe::Unavailable),
            ("bad-json", "not json", 0, Probe::Unavailable),
        ];
        for (tag, response, exit, expected) in cases {
            let dir = bin_dir(&format!("show-{tag}"));
            let cli = cli_that_prints(&dir, response, exit);
            assert_eq!(probe_worktree(&cli, "repo::/p"), expected, "{tag}");
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    #[test]
    fn an_activation_that_answers_ok_false_is_refused() {
        let dir = bin_dir("activate-refused");
        let cli = cli_that_prints(&dir, r#"{"ok":false,"error":{"code":"denied"}}"#, 1);
        assert_eq!(activate_worktree(&cli, "repo::/p"), Activation::Refused);
        let _ = std::fs::remove_dir_all(&dir);

        let dir = bin_dir("activate-ok");
        let cli = cli_that_prints(&dir, r#"{"ok":true,"result":{"activated":true}}"#, 0);
        assert_eq!(activate_worktree(&cli, "repo::/p"), Activation::Ok);
        let _ = std::fs::remove_dir_all(&dir);

        let dir = bin_dir("activate-unavailable");
        let cli = cli_that_prints(&dir, "", 1);
        assert_eq!(activate_worktree(&cli, "repo::/p"), Activation::Unavailable);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn an_existing_worktree_is_activated_by_id_without_a_notice() {
        let bin = bin_dir("open-existing");
        let cli = fake_orca(&bin, success_cli_body());
        let fake = FakeNotifier::new();
        let origin = orca_origin(Some("repo::/p"));
        let out = open_orca(
            &origin,
            &target("/p/alpha"),
            &env_for(&bin, Some(cli)),
            &fake,
        )
        .await;
        assert_eq!(out, FocusOutcome::Focused);
        assert!(fake.shown().is_empty(), "success must not notify");
        assert_eq!(
            std::fs::read_to_string(bin.join("activated")).unwrap(),
            "id:repo::/p"
        );
        let calls = calls_of(&bin);
        assert!(calls.iter().any(|l| l == "arg:show"), "{calls:?}");
        assert!(calls.iter().any(|l| l == "arg:activate"), "{calls:?}");
        assert!(!calls.iter().any(|l| l == "arg:ps"), "{calls:?}");
        let _ = std::fs::remove_dir_all(&bin);
    }

    #[tokio::test]
    async fn without_an_id_the_deepest_worktree_containing_the_directory_is_used() {
        let bin = bin_dir("open-deep");
        let outer = bin.join("outer");
        let inner = outer.join("inner");
        let cwd = inner.join("leaf");
        std::fs::create_dir_all(&cwd).unwrap();
        let cli = fake_orca(
            &bin,
            &format!(
                r#"case "$1 $2" in
 'worktree ps') printf '%s' '{{"ok":true,"result":{{"worktrees":[{{"worktreeId":"repo::/outer","path":"{}"}},{{"worktreeId":"repo::/inner","path":"{}"}}]}}}}' ;;
 'worktree show') printf '%s' '{{"ok":true,"result":{{"worktree":{{"isArchived":false}}}}}}' ;;
 'worktree activate') printf '%s' "$4" > "$(dirname "$0")/activated"; printf '%s' '{{"ok":true,"result":{{"activated":true}}}}' ;;
 *) exit 1 ;;
esac"#,
                outer.display(),
                inner.display()
            ),
        );
        let fake = FakeNotifier::new();
        let origin = orca_origin(None);
        let out = open_orca(
            &origin,
            &target(&cwd.to_string_lossy()),
            &env_for(&bin, Some(cli)),
            &fake,
        )
        .await;
        assert_eq!(out, FocusOutcome::Focused);
        assert!(fake.shown().is_empty());
        assert_eq!(
            std::fs::read_to_string(bin.join("activated")).unwrap(),
            "id:repo::/inner"
        );
        let _ = std::fs::remove_dir_all(&bin);
    }

    #[tokio::test]
    async fn a_dead_claude_opens_only_the_worktree() {
        let bin = bin_dir("open-dead");
        fake_terminal(&bin);
        let cli = fake_orca(&bin, success_cli_body());
        let proc_root = crate::procinfo::fake::proc_tree("orca-open-dead", &[]);
        let mut env = env_for(&bin, Some(cli));
        env.proc_root = proc_root.clone();
        let mut t = target("/p/alpha");
        t.claude = Some(ProcId {
            pid: 4_000_020,
            starttime: 123,
        });
        let fake = FakeNotifier::new();
        let out = open_orca(&orca_origin(Some("repo::/p")), &t, &env, &fake).await;
        assert_eq!(out, FocusOutcome::Focused);
        assert!(fake.shown().is_empty());
        assert!(
            !bin.join("terminal-argv").exists(),
            "a terminal was opened for a dead claude"
        );
        assert_eq!(
            std::fs::read_to_string(bin.join("activated")).unwrap(),
            "id:repo::/p"
        );
        let _ = std::fs::remove_dir_all(&bin);
        crate::procinfo::fake::drop_tree(&proc_root);
    }

    #[tokio::test]
    async fn the_worktree_id_is_one_argument_after_the_id_prefix() {
        let bin = bin_dir("open-dash");
        let cli = fake_orca(&bin, success_cli_body());
        let fake = FakeNotifier::new();
        let origin = orca_origin(Some("-starts-with-dash"));
        let out = open_orca(
            &origin,
            &target("/p/alpha"),
            &env_for(&bin, Some(cli)),
            &fake,
        )
        .await;
        assert_eq!(out, FocusOutcome::Focused);
        let calls = calls_of(&bin);
        assert_eq!(
            calls
                .iter()
                .filter(|l| *l == "arg:id:-starts-with-dash")
                .count(),
            2,
            "{calls:?}"
        );
        assert!(
            !calls.iter().any(|l| l == "arg:-starts-with-dash"),
            "{calls:?}"
        );
        let _ = std::fs::remove_dir_all(&bin);
    }

    #[tokio::test]
    async fn a_gone_worktree_shows_its_notice_and_opens_nothing() {
        let bin = bin_dir("open-gone");
        let cli = fake_orca(
            &bin,
            r#"case "$1 $2" in
 'worktree show') printf '%s' '{"ok":false,"error":{"code":"selector_not_found"}}'; exit 1 ;;
 'worktree activate') echo activated >> "$(dirname "$0")/calls.log"; printf '%s' '{"ok":true,"result":{"activated":true}}' ;;
 *) exit 1 ;;
esac"#,
        );
        let fake = FakeNotifier::new();
        let out = open_orca(
            &orca_origin(Some("repo::/p")),
            &target("/p/alpha"),
            &env_for(&bin, Some(cli)),
            &fake,
        )
        .await;
        assert_eq!(out, FocusOutcome::Shown);
        assert_eq!(
            last_body(&fake).await,
            "O worktree desta sessão não existe mais no Orca. /p/alpha"
        );
        let calls = calls_of(&bin);
        assert!(calls.iter().any(|l| l == "arg:show"), "{calls:?}");
        assert!(!calls.iter().any(|l| l == "arg:activate"), "{calls:?}");
        let _ = std::fs::remove_dir_all(&bin);
    }

    #[tokio::test]
    async fn a_missing_cli_shows_its_notice() {
        let bin = bin_dir("open-nocli");
        let fake = FakeNotifier::new();
        let out = open_orca(
            &orca_origin(Some("repo::/p")),
            &target("/p/alpha"),
            &env_for(&bin, None),
            &fake,
        )
        .await;
        assert_eq!(out, FocusOutcome::Shown);
        assert_eq!(last_body(&fake).await, "Não achei o CLI do Orca. /p/alpha");
        assert!(!bin.join("calls.log").exists());
        let _ = std::fs::remove_dir_all(&bin);
    }

    #[tokio::test]
    async fn a_cli_that_does_not_answer_shows_its_notice() {
        let bin = bin_dir("open-noanswer");
        let cli = fake_orca(&bin, "exit 1");
        let fake = FakeNotifier::new();
        let out = open_orca(
            &orca_origin(Some("repo::/p")),
            &target("/p/alpha"),
            &env_for(&bin, Some(cli.clone())),
            &fake,
        )
        .await;
        assert_eq!(out, FocusOutcome::Shown);
        assert_eq!(last_body(&fake).await, "O Orca não respondeu. /p/alpha");
        assert!(!calls_of(&bin).iter().any(|l| l == "arg:activate"));
        let _ = std::fs::remove_dir_all(&bin);

        let bin = bin_dir("open-noanswer-ps");
        let cli = fake_orca(&bin, "exit 1");
        let fake = FakeNotifier::new();
        let out = open_orca(
            &orca_origin(None),
            &target("/p/alpha"),
            &env_for(&bin, Some(cli)),
            &fake,
        )
        .await;
        assert_eq!(out, FocusOutcome::Shown);
        assert_eq!(last_body(&fake).await, "O Orca não respondeu. /p/alpha");
        assert!(calls_of(&bin).iter().any(|l| l == "arg:ps"));
        let _ = std::fs::remove_dir_all(&bin);
    }

    #[tokio::test]
    async fn a_refused_activation_shows_its_notice() {
        let bin = bin_dir("open-refused");
        let cli = fake_orca(
            &bin,
            r#"case "$1 $2" in
 'worktree show') printf '%s' '{"ok":true,"result":{"worktree":{"isArchived":false}}}' ;;
 'worktree activate') printf '%s' '{"ok":false,"error":{"code":"denied"}}'; exit 1 ;;
 *) exit 1 ;;
esac"#,
        );
        let fake = FakeNotifier::new();
        let out = open_orca(
            &orca_origin(Some("repo::/p")),
            &target("/p/alpha"),
            &env_for(&bin, Some(cli)),
            &fake,
        )
        .await;
        assert_eq!(out, FocusOutcome::Shown);
        assert_eq!(
            last_body(&fake).await,
            "O Orca recusou abrir o worktree. /p/alpha"
        );
        let calls = calls_of(&bin);
        assert!(calls.iter().any(|l| l == "arg:activate"), "{calls:?}");
        let _ = std::fs::remove_dir_all(&bin);
    }

    #[tokio::test]
    async fn no_worktree_for_the_directory_shows_its_notice() {
        let bin = bin_dir("open-noworktree");
        let cli = fake_orca(
            &bin,
            r#"case "$1 $2" in
 'worktree ps') printf '%s' '{"ok":true,"result":{"worktrees":[{"worktreeId":"repo::/elsewhere","path":"/elsewhere"}]}}' ;;
 *) exit 1 ;;
esac"#,
        );
        let fake = FakeNotifier::new();
        let out = open_orca(
            &orca_origin(None),
            &target("/p/alpha"),
            &env_for(&bin, Some(cli)),
            &fake,
        )
        .await;
        assert_eq!(out, FocusOutcome::Shown);
        assert_eq!(
            last_body(&fake).await,
            "Não achei o worktree desta sessão no Orca. /p/alpha"
        );
        assert!(!calls_of(&bin).iter().any(|l| l == "arg:show"));
        let _ = std::fs::remove_dir_all(&bin);
    }

    #[tokio::test]
    async fn the_orca_notice_still_copies_the_directory() {
        let bin = bin_dir("open-copy");
        write_tool(
            &bin,
            "wl-copy",
            "#!/bin/sh\ncat > \"$(dirname \"$0\")/copied\"\n",
        );
        let cli = fake_orca(
            &bin,
            r#"case "$1 $2" in
 'worktree show') printf '%s' '{"ok":false,"error":{"code":"selector_not_found"}}'; exit 1 ;;
 *) exit 1 ;;
esac"#,
        );
        let mut env = env_for(&bin, Some(cli));
        env.display = Some(":0".into());
        env.session_type = Some("wayland".into());
        let fake = FakeNotifier::new();
        let out = open_orca(
            &orca_origin(Some("repo::/p")),
            &target("/p/alpha & co"),
            &env,
            &fake,
        )
        .await;
        assert_eq!(out, FocusOutcome::Copied);
        assert_eq!(
            std::fs::read_to_string(bin.join("copied")).unwrap(),
            "/p/alpha & co"
        );
        assert_eq!(
            last_body(&fake).await,
            "O worktree desta sessão não existe mais no Orca. /p/alpha &amp; co"
        );
        let _ = std::fs::remove_dir_all(&bin);
    }

    fn terminal_cli_body() -> &'static str {
        r#"case "$1 $2" in
 'worktree show') printf '%s' '{"ok":true,"result":{"worktree":{"isArchived":false}}}' ;;
 'worktree activate') printf '%s' "$4" > "$(dirname "$0")/activated"; printf '%s' '{"ok":true,"result":{"activated":true}}' ;;
 'terminal list') [ -f "$(dirname "$0")/activated" ] || exit 1; printf '%s' '{"ok":true,"result":{"terminals":[{"handle":"term_a","tabId":"11111111-1111-1111-1111-111111111111","leafId":"aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa"},{"handle":"term_b","tabId":"22222222-2222-2222-2222-222222222222","leafId":"bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb"}]}}' ;;
 'terminal switch') printf '%s' "$4" > "$(dirname "$0")/switched"; printf '%s' '{"ok":true,"result":{"focus":{"navigated":true}}}' ;;
 *) exit 1 ;;
esac"#
    }

    const TARGET_B: &str =
        "22222222-2222-2222-2222-222222222222:bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb";

    #[tokio::test]
    async fn the_terminal_of_the_origin_is_switched_to() {
        let bin = bin_dir("open-switch");
        let cli = fake_orca(&bin, terminal_cli_body());
        let proc_root =
            crate::procinfo::fake::proc_tree("orca-open-switch", &[(4_000_050, "claude", 1, 505)]);
        let mut env = env_for(&bin, Some(cli));
        env.proc_root = proc_root.clone();
        let mut t = target("/p/alpha");
        t.claude = Some(ProcId {
            pid: 4_000_050,
            starttime: 505,
        });
        let origin = SessionOrigin {
            kind: "orca".into(),
            id: Some("repo::/p".into()),
            target: Some(TARGET_B.into()),
        };
        let fake = FakeNotifier::new();
        let out = open_orca(&origin, &t, &env, &fake).await;
        assert_eq!(out, FocusOutcome::Focused);
        assert!(fake.shown().is_empty());
        assert_eq!(
            std::fs::read_to_string(bin.join("activated")).unwrap(),
            "id:repo::/p"
        );
        assert_eq!(
            std::fs::read_to_string(bin.join("switched")).unwrap(),
            "term_b"
        );
        let calls = calls_of(&bin);
        let activate = calls.iter().position(|l| l == "arg:activate").unwrap();
        let switch = calls.iter().position(|l| l == "arg:switch").unwrap();
        assert!(activate < switch, "{calls:?}");
        assert!(calls.iter().any(|l| l == "arg:term_b"), "{calls:?}");
        let _ = std::fs::remove_dir_all(&bin);
        crate::procinfo::fake::drop_tree(&proc_root);
    }

    #[tokio::test]
    async fn a_missing_terminal_does_nothing_more() {
        let bin = bin_dir("open-missing-terminal");
        let cli = fake_orca(&bin, terminal_cli_body());
        let proc_root = crate::procinfo::fake::proc_tree(
            "orca-missing-terminal",
            &[(4_000_051, "claude", 1, 506)],
        );
        let mut env = env_for(&bin, Some(cli));
        env.proc_root = proc_root.clone();
        let mut t = target("/p/alpha");
        t.claude = Some(ProcId {
            pid: 4_000_051,
            starttime: 506,
        });
        let origin = SessionOrigin {
            kind: "orca".into(),
            id: Some("repo::/p".into()),
            target: Some(
                "dddddddd-dddd-dddd-dddd-dddddddddddd:eeeeeeee-eeee-eeee-eeee-eeeeeeeeeeee".into(),
            ),
        };
        let fake = FakeNotifier::new();
        let out = open_orca(&origin, &t, &env, &fake).await;
        assert_eq!(out, FocusOutcome::Focused);
        assert!(
            fake.shown().is_empty(),
            "a missing terminal must not notify"
        );
        assert_eq!(
            std::fs::read_to_string(bin.join("activated")).unwrap(),
            "id:repo::/p"
        );
        assert!(
            !bin.join("switched").exists(),
            "terminal switch ran without a matching terminal"
        );
        assert!(!calls_of(&bin).iter().any(|l| l == "arg:switch"));
        let _ = std::fs::remove_dir_all(&bin);
        crate::procinfo::fake::drop_tree(&proc_root);
    }

    #[tokio::test]
    async fn a_dead_claude_never_switches_a_terminal() {
        let bin = bin_dir("open-dead-switch");
        let cli = fake_orca(&bin, terminal_cli_body());
        let proc_root = crate::procinfo::fake::proc_tree("orca-dead-switch", &[]);
        let mut env = env_for(&bin, Some(cli));
        env.proc_root = proc_root.clone();
        let mut t = target("/p/alpha");
        t.claude = Some(ProcId {
            pid: 4_000_052,
            starttime: 507,
        });
        let origin = SessionOrigin {
            kind: "orca".into(),
            id: Some("repo::/p".into()),
            target: Some(TARGET_B.into()),
        };
        let fake = FakeNotifier::new();
        let out = open_orca(&origin, &t, &env, &fake).await;
        assert_eq!(out, FocusOutcome::Focused);
        assert!(fake.shown().is_empty());
        assert_eq!(
            std::fs::read_to_string(bin.join("activated")).unwrap(),
            "id:repo::/p"
        );
        assert!(
            !bin.join("switched").exists(),
            "a dead claude must not switch a terminal"
        );
        assert!(!calls_of(&bin).iter().any(|l| l == "arg:terminal"));
        let _ = std::fs::remove_dir_all(&bin);
        crate::procinfo::fake::drop_tree(&proc_root);
    }
}
