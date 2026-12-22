//! The `Abrir` rule for a session whose origin is Orca (AD-048).

use super::run_with_timeout;
use std::path::Path;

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
    let Some(output) = run_with_timeout(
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
    let Some(output) = run_with_timeout(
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

#[cfg(test)]
mod tests {
    use super::*;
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

    #[test]
    fn a_worktree_id_with_a_control_character_is_not_valid() {
        assert!(valid_worktree_id("repo::/p/alpha"));
        assert!(valid_worktree_id("-starts-with-dash"));
        assert!(!valid_worktree_id(""));
        assert!(!valid_worktree_id("a\nb"));
        assert!(!valid_worktree_id("a\u{0}b"));
        assert!(!valid_worktree_id(&"a".repeat(513)));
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
                0,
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
        let cli = cli_that_prints(&dir, r#"{"ok":false,"error":{"code":"denied"}}"#, 0);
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
}
