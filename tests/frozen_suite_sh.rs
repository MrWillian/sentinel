//! `dev/frozen-suite.sh` accepts only what AGE-17 allows, each case in a temporary repository.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const LIB: &str = "pub fn one() -> u32 {
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn literal() -> Body {
        Body {
            id: 1,
        }
    }

    #[test]
    fn one_is_one() {
        assert_eq!(one(), 1);
    }
}
";

const INTEGRATION: &str = "#[test]
fn integration() {
    assert_eq!(2 + 2, 4);
}
";

struct Repo(PathBuf);

impl Repo {
    /// A repository whose first commit, tagged `base`, holds `LIB` and `INTEGRATION`.
    fn new(tag: &str) -> Repo {
        let dir =
            std::env::temp_dir().join(format!("sentinel-frozen-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let repo = Repo(dir);
        repo.git(&["init", "-q"]);
        repo.write("src/lib.rs", LIB);
        repo.write("tests/it.rs", INTEGRATION);
        repo.commit();
        repo.git(&["tag", "base"]);
        repo
    }

    fn git(&self, args: &[&str]) {
        let status = Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@localhost"])
            .args(args)
            .current_dir(&self.0)
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?}");
    }

    fn write(&self, file: &str, text: &str) {
        let path = self.0.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn commit(&self) {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "--no-gpg-sign", "-m", "c"]);
    }

    fn check(&self) -> Output {
        Command::new("sh")
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("dev/frozen-suite.sh"))
            .arg("base")
            .current_dir(&self.0)
            .output()
            .unwrap()
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn text(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn frozen_suite_accepts_an_added_struct_field_and_new_tests() {
    let repo = Repo::new("accept");
    let lib = LIB
        .replace(
            "            id: 1,\n",
            "            id: 1,\n            agent: None,\n",
        )
        .replace(
            "    #[test]\n    fn one_is_one",
            "    fn helper() -> u32 {\n        one()\n    }\n\n    #[test]\n    fn helper_is_one() {\n        assert_eq!(helper(), 1);\n    }\n\n    #[test]\n    fn one_is_one",
        );
    repo.write("src/lib.rs", &lib.replace("    1\n}", "    0 + 1\n}"));
    repo.write(
        "tests/new.rs",
        "#[test]\nfn another() {\n    assert!(true);\n}\n",
    );
    repo.commit();
    let out = repo.check();
    assert!(out.status.success(), "{out:?}");
}

#[test]
fn frozen_suite_rejects_a_loosened_assert() {
    let repo = Repo::new("loosened");
    repo.write(
        "src/lib.rs",
        &LIB.replace("assert_eq!(one(), 1);", "assert!(one() > 0);"),
    );
    repo.commit();
    let out = repo.check();
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(
        text(&out).contains("fn one_is_one: corpo alterado"),
        "{out:?}"
    );

    // Adding a line that is not a new field is refused too.
    repo.write(
        "src/lib.rs",
        &LIB.replace("        assert_eq!", "        return;\n        assert_eq!"),
    );
    repo.commit();
    assert_eq!(repo.check().status.code(), Some(1));
}

#[test]
fn frozen_suite_rejects_a_removed_test() {
    let repo = Repo::new("removed");
    let without = LIB.replace(
        "\n    #[test]\n    fn one_is_one() {\n        assert_eq!(one(), 1);\n    }\n",
        "",
    );
    assert_ne!(without, LIB);
    repo.write("src/lib.rs", &without);
    repo.commit();
    let out = repo.check();
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(text(&out).contains("fn one_is_one: sumiu"), "{out:?}");
}

#[test]
fn frozen_suite_rejects_an_edited_test_in_tests_dir() {
    let repo = Repo::new("edited");
    repo.write(
        "tests/it.rs",
        &INTEGRATION.replace("2 + 2, 4", "2 + 2, 2 + 2"),
    );
    repo.commit();
    let out = repo.check();
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(text(&out).contains("tests/it.rs"), "{out:?}");

    // So is switching it off.
    repo.write(
        "tests/it.rs",
        &INTEGRATION.replace("#[test]", "#[test]\n#[ignore]"),
    );
    repo.commit();
    assert_eq!(repo.check().status.code(), Some(1));
}

const INSTALL_BASE: &str = "#[test]\nfn new() {\n    assert_eq!(1, 1);\n}\n\n#[test]\nfn install_writes_icon_and_desktop_icon_line() {\n    assert_eq!(2, 2);\n}\n";
const INSTALL_REFERENCE: &str = "#[test]\nfn new() {\n    assert_eq!(1, 1);\n}\n\n#[test]\nfn install_writes_icon_and_desktop_icon_line() {\n    assert_eq!(2 + 0, 2);\n}\n";
const INSTALL_EDITED: &str = "#[test]\nfn new() {\n    assert_eq!(1, 1);\n}\n\n#[test]\nfn install_writes_icon_and_desktop_icon_line() {\n    assert_eq!(2 + 0, 1 + 1);\n}\n";

/// A repository whose base has the old install tests and whose `ebe9101` tag
/// has the reference body of the listed exception.
fn exception_repo(tag: &str) -> Repo {
    let repo = Repo::new(tag);
    repo.write("tests/install.rs", INSTALL_BASE);
    repo.commit();
    repo.git(&["tag", "-f", "base"]);
    repo.write("tests/install.rs", INSTALL_REFERENCE);
    repo.commit();
    repo.git(&["tag", "ebe9101"]);
    repo
}

#[test]
fn frozen_suite_exception_accepts_a_listed_body_equal_to_reference() {
    let repo = exception_repo("exception-ok");
    let out = repo.check();
    assert!(out.status.success(), "{out:?}");
}

#[test]
fn frozen_suite_accepts_the_origin_field_and_rejects_any_other_added_line() {
    let repo = Repo::new("origin-field");
    let with_origin = LIB.replace(
        "            id: 1,\n",
        "            id: 1,\n            origin: Some(origin),\n",
    );
    repo.write("src/lib.rs", &with_origin);
    repo.commit();
    let out = repo.check();
    assert!(out.status.success(), "{out:?}");

    let repo = Repo::new("origin-other");
    let with_other = LIB.replace(
        "            id: 1,\n",
        "            id: 1,\n            other: None,\n",
    );
    repo.write("src/lib.rs", &with_other);
    repo.commit();
    let out = repo.check();
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(text(&out).contains("fn literal: corpo alterado"), "{out:?}");
}

#[test]
fn frozen_suite_accepts_the_session_origin_fields_only_as_none_in_their_files() {
    let cases = [
        ("src/daemon/stream.rs", "workspace: None,", true),
        ("widget/src/model.rs", "workspace: None,", true),
        ("widget/src/ui.rs", "workspace: None,", true),
        ("widget/src/view.rs", "symbol: None,", true),
        ("widget/src/view.rs", "place: None,", true),
        // Mutations: another value, or a file the feature does not touch.
        ("widget/src/view.rs", "symbol: Some(x),", false),
        ("widget/src/view.rs", "place: Some(x),", false),
        ("widget/src/model.rs", "workspace: Some(x),", false),
        ("widget/src/view.rs", "workspace: None,", false),
        ("widget/src/model.rs", "symbol: None,", false),
        ("src/lib.rs", "workspace: None,", false),
        ("src/lib.rs", "place: None,", false),
    ];
    for (n, (file, line, accepted)) in cases.into_iter().enumerate() {
        let repo = Repo::new(&format!("origin-fields-{n}"));
        // `src/lib.rs` is in the base already.
        if file != "src/lib.rs" {
            repo.write(file, LIB);
            repo.commit();
            repo.git(&["tag", "-f", "base"]);
        }
        repo.write(
            file,
            &LIB.replace(
                "            id: 1,\n",
                &format!("            id: 1,\n            {line}\n"),
            ),
        );
        repo.commit();
        let out = repo.check();
        assert_eq!(out.status.success(), accepted, "{file} {line}: {out:?}");
        if !accepted {
            assert!(text(&out).contains("fn literal: corpo alterado"), "{out:?}");
        }
    }
}

#[test]
fn frozen_suite_exception_rejects_a_listed_body_different_from_reference() {
    let repo = exception_repo("exception-bad");
    repo.write("tests/install.rs", INSTALL_EDITED);
    repo.commit();
    let out = repo.check();
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(
        text(&out).contains("fn install_writes_icon_and_desktop_icon_line: corpo alterado"),
        "{out:?}"
    );
}

const FOCUS_BASE: &str = "#[cfg(test)]
mod tests {
    #[test]
    fn missing_terminal_and_missing_cwd_fall_back_to_the_notice() {
        assert_eq!(
            last_body(&fake).await,
            format!(\"Sessão em {}\", session.display())
        );
    }

    #[test]
    fn fallback_copies_dir_or_shows_session_path() {
        assert_eq!(
            last_body(&fake).await,
            \"Não foi possível abrir a sessão; diretório copiado: /p/alpha &amp; co\"
        );
        assert_eq!(
            last_body(&fake).await,
                \"Sessão em /p/alpha &amp; co\",
            \"{display:?}/{kind:?}\"
        );
    }

    #[test]
    fn a_session_without_a_known_claude_only_shows_the_notice() {
        assert_eq!(
            last_body(&fake).await,
            format!(\"Sessão em {}\", session.display())
        );
    }
}
";

const FOCUS_WRONG_TEST: &str = "#[cfg(test)]
mod tests {
    #[test]
    fn another_test() {
        assert_eq!(
            last_body(&fake).await,
            format!(\"Sessão em {}\", session.display())
        );
    }
}
";

fn focus_notice_head(base: &str) -> String {
    base.replace(
        "            format!(\"Sessão em {}\", session.display())",
        "            format!(\n                \"Não sei se o Claude ainda está rodando, então não retomo a sessão. {}\",\n                session.display()\n            )",
    )
    .replace(
        "\"Não foi possível abrir a sessão; diretório copiado: /p/alpha &amp; co\"",
        "\"Não achei o gnome-terminal para retomar a sessão. /p/alpha &amp; co\"",
    )
    .replace(
        "\"Sessão em /p/alpha &amp; co\",",
        "\"Não achei o gnome-terminal para retomar a sessão. /p/alpha &amp; co\",",
    )
}

#[test]
fn frozen_suite_accepts_only_the_ab_r_45_notice_text_in_focus_tests() {
    let repo = Repo::new("focus-notice");
    repo.write("src/focus.rs", FOCUS_BASE);
    repo.commit();
    repo.git(&["tag", "-f", "base"]);
    let accepted = focus_notice_head(FOCUS_BASE);
    repo.write("src/focus.rs", &accepted);
    repo.commit();
    let out = repo.check();
    assert!(out.status.success(), "{out:?}");

    // Any other line changed in the same listed tests is rejected.
    let extra = accepted.replace(
        "            last_body(&fake).await,",
        "            last_body(&fake).await.trim(),",
    );
    assert_ne!(extra, accepted);
    repo.write("src/focus.rs", &extra);
    repo.commit();
    let out = repo.check();
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(
        text(&out).contains("fn fallback_copies_dir_or_shows_session_path: corpo alterado"),
        "{out:?}"
    );

    // The same notice swap in a test not listed is rejected too.
    let repo = Repo::new("focus-notice-wrong");
    repo.write("src/focus.rs", FOCUS_WRONG_TEST);
    repo.commit();
    repo.git(&["tag", "-f", "base"]);
    repo.write("src/focus.rs", &focus_notice_head(FOCUS_WRONG_TEST));
    repo.commit();
    let out = repo.check();
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(
        text(&out).contains("fn another_test: corpo alterado"),
        "{out:?}"
    );
}

const STOP_FAILURE_HELPER: &str = "fn sentinel_entries() -> Value {\n    json!({\n        \"Stop\": [],\n        \"UserPromptSubmit\": []\n    })\n}\n";
const STOP_FAILURE_LINE: &str = "        \"StopFailure\": [{ \"hooks\": [{ \"type\": \"command\", \"command\": command.as_str() }] }],";

fn with_stop_failure_line(base: &str, line: &str) -> String {
    base.replace(
        "        \"Stop\": [],\n",
        &format!("        \"Stop\": [],\n{line}\n"),
    )
}

#[test]
fn frozen_suite_accepts_only_the_stop_failure_entry_in_install_helper() {
    let accepted = with_stop_failure_line(STOP_FAILURE_HELPER, STOP_FAILURE_LINE);
    let repo = Repo::new("stop-failure-install");
    repo.write("tests/install.rs", STOP_FAILURE_HELPER);
    repo.commit();
    repo.git(&["tag", "-f", "base"]);
    repo.git(&["tag", "-f", "ebe9101"]);
    repo.write("tests/install.rs", &accepted);
    repo.commit();
    let out = repo.check();
    assert!(out.status.success(), "{out:?}");

    // The same line with another value is rejected.
    let other_value = with_stop_failure_line(
        STOP_FAILURE_HELPER,
        "        \"StopCancelled\": [{ \"hooks\": [{ \"type\": \"command\", \"command\": command.as_str() }] }],",
    );
    let repo = Repo::new("stop-failure-value");
    repo.write("tests/install.rs", STOP_FAILURE_HELPER);
    repo.commit();
    repo.git(&["tag", "-f", "base"]);
    repo.git(&["tag", "-f", "ebe9101"]);
    repo.write("tests/install.rs", &other_value);
    repo.commit();
    let out = repo.check();
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(
        text(&out).contains("fn sentinel_entries: corpo alterado"),
        "{out:?}"
    );

    // The exact line is accepted only in tests/install.rs.
    let repo = Repo::new("stop-failure-file");
    repo.write("tests/other.rs", STOP_FAILURE_HELPER);
    repo.commit();
    repo.git(&["tag", "-f", "base"]);
    repo.write("tests/other.rs", &accepted);
    repo.commit();
    let out = repo.check();
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(
        text(&out).contains("fn sentinel_entries: corpo alterado"),
        "{out:?}"
    );
}

const SETTINGS_EVENTS_BASE: &str = "#[cfg(test)]
mod tests {
    #[test]
    fn permission_hook_timeout_is_timeout_plus_10() {
        for pair in [(120, 130), (30, 40)] {
            for event in [\"Notification\", \"Stop\", \"UserPromptSubmit\"] {
                assert_eq!(event, event);
            }
        }
    }
}
";
const SETTINGS_EVENTS_LINE: &str =
    "            for event in [\"Notification\", \"Stop\", \"UserPromptSubmit\"] {";
const SETTINGS_EVENTS_HEAD: &str =
    "            for event in [\"Notification\", \"Stop\", \"StopFailure\", \"UserPromptSubmit\"] {";

fn with_settings_events_line(base: &str, line: &str) -> String {
    base.replace(SETTINGS_EVENTS_LINE, line)
}

#[test]
fn frozen_suite_accepts_only_the_stop_failure_event_in_settings_test() {
    let accepted = with_settings_events_line(SETTINGS_EVENTS_BASE, SETTINGS_EVENTS_HEAD);
    let repo = Repo::new("stop-failure-settings");
    repo.write("src/installer/settings.rs", SETTINGS_EVENTS_BASE);
    repo.commit();
    repo.git(&["tag", "-f", "base"]);
    repo.write("src/installer/settings.rs", &accepted);
    repo.commit();
    let out = repo.check();
    assert!(out.status.success(), "{out:?}");

    // Another event value is rejected.
    let other_value = with_settings_events_line(
        SETTINGS_EVENTS_BASE,
        "            for event in [\"Notification\", \"Stop\", \"StopCancelled\", \"UserPromptSubmit\"] {",
    );
    let repo = Repo::new("stop-failure-settings-value");
    repo.write("src/installer/settings.rs", SETTINGS_EVENTS_BASE);
    repo.commit();
    repo.git(&["tag", "-f", "base"]);
    repo.write("src/installer/settings.rs", &other_value);
    repo.commit();
    let out = repo.check();
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(
        text(&out).contains("fn permission_hook_timeout_is_timeout_plus_10: corpo alterado"),
        "{out:?}"
    );

    // The exact swap in another function is rejected.
    let other_fn =
        SETTINGS_EVENTS_BASE.replace("permission_hook_timeout_is_timeout_plus_10", "another_test");
    let repo = Repo::new("stop-failure-settings-fn");
    repo.write("src/installer/settings.rs", &other_fn);
    repo.commit();
    repo.git(&["tag", "-f", "base"]);
    repo.write(
        "src/installer/settings.rs",
        &with_settings_events_line(&other_fn, SETTINGS_EVENTS_HEAD),
    );
    repo.commit();
    let out = repo.check();
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(
        text(&out).contains("fn another_test: corpo alterado"),
        "{out:?}"
    );
}

#[test]
fn frozen_suite_accepts_generation_id_none_only_in_the_two_listed_files() {
    let field = |line: &str| {
        LIB.replace(
            "            id: 1,\n",
            &format!("            id: 1,\n            {line}\n"),
        )
    };
    for (tag, file, line, accepted) in [
        (
            "gen-eventlog",
            "src/eventlog.rs",
            "generation_id: None,",
            true,
        ),
        ("gen-render", "src/render.rs", "generation_id: None,", true),
        (
            "gen-other-file",
            "src/lib.rs",
            "generation_id: None,",
            false,
        ),
        (
            "gen-value",
            "src/render.rs",
            "generation_id: Some(turn),",
            false,
        ),
    ] {
        let repo = Repo::new(tag);
        // `src/lib.rs` is in the base already.
        if file != "src/lib.rs" {
            repo.write(file, LIB);
            repo.commit();
            repo.git(&["tag", "-f", "base"]);
        }
        repo.write(file, &field(line));
        repo.commit();
        let out = repo.check();
        assert_eq!(out.status.success(), accepted, "{tag}: {out:?}");
        if !accepted {
            assert!(text(&out).contains("fn literal: corpo alterado"), "{out:?}");
        }
    }
}

const UPDATE_FLAKE_BASE: &str = "#[test]
fn check_without_network_exits_1() {
    let closed = {
        let l = TcpListener::bind(\"127.0.0.1:0\").unwrap();
        format!(\"http://{}\", l.local_addr().unwrap())
    };
    assert_eq!(closed, closed);
}

#[test]
fn update_no_connection_says_sem_rede() {
    let closed = {
        let l = TcpListener::bind(\"127.0.0.1:0\").unwrap();
        format!(\"http://{}\", l.local_addr().unwrap())
    };
    assert_eq!(closed, closed);
}
";

const UPDATE_FLAKE_HELPER: &str = "fn refusing_base() -> (String, TcpSocket) {
    unimplemented!()
}

";

fn update_flake_head(base: &str) -> String {
    base.replace(
        "    let closed = {\n        let l = TcpListener::bind(\"127.0.0.1:0\").unwrap();\n        format!(\"http://{}\", l.local_addr().unwrap())\n    };\n",
        "    let (closed, _held) = refusing_base();\n",
    )
}

#[test]
fn frozen_suite_accepts_only_the_refusing_base_swap_in_the_two_update_cli_tests() {
    let repo = Repo::new("update-flake");
    repo.write("tests/update_cli.rs", UPDATE_FLAKE_BASE);
    repo.commit();
    repo.git(&["tag", "-f", "base"]);
    let accepted = update_flake_head(UPDATE_FLAKE_BASE);
    assert_ne!(accepted, UPDATE_FLAKE_BASE);
    let head = format!("{UPDATE_FLAKE_HELPER}{accepted}");
    repo.write("tests/update_cli.rs", &head);
    repo.commit();
    let out = repo.check();
    assert!(out.status.success(), "{out:?}");

    // Any other line added inside one of the listed tests is rejected.
    let extra = accepted.replace(
        "    assert_eq!(closed, closed);\n",
        "    assert_eq!(closed, closed);\n    // outra linha\n",
    );
    repo.write(
        "tests/update_cli.rs",
        &format!("{UPDATE_FLAKE_HELPER}{extra}"),
    );
    repo.commit();
    let out = repo.check();
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(
        text(&out).contains("fn check_without_network_exits_1: corpo alterado"),
        "{out:?}"
    );

    // The replacement line has to be exactly the refusing_base() call.
    let wrong = accepted.replacen(
        "    let (closed, _held) = refusing_base();\n",
        "    let (closed, _held) = refusing_base_now();\n",
        1,
    );
    assert_ne!(wrong, accepted);
    repo.write(
        "tests/update_cli.rs",
        &format!("{UPDATE_FLAKE_HELPER}{wrong}"),
    );
    repo.commit();
    let out = repo.check();
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(
        text(&out).contains("fn check_without_network_exits_1: corpo alterado"),
        "{out:?}"
    );

    // The same swap in an unlisted test is rejected.
    let repo = Repo::new("update-flake-unlisted");
    let unlisted = "#[test]\nfn another_test() {\n    let closed = {\n        let l = TcpListener::bind(\"127.0.0.1:0\").unwrap();\n        format!(\"http://{}\", l.local_addr().unwrap())\n    };\n    assert_eq!(closed, closed);\n}\n";
    repo.write("tests/update_cli.rs", unlisted);
    repo.commit();
    repo.git(&["tag", "-f", "base"]);
    repo.write("tests/update_cli.rs", &update_flake_head(unlisted));
    repo.commit();
    let out = repo.check();
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(
        text(&out).contains("fn another_test: corpo alterado"),
        "{out:?}"
    );

    // Nor is it accepted in another file with the same test names.
    let repo = Repo::new("update-flake-other-file");
    repo.write("tests/other.rs", UPDATE_FLAKE_BASE);
    repo.commit();
    repo.git(&["tag", "-f", "base"]);
    repo.write("tests/other.rs", &update_flake_head(UPDATE_FLAKE_BASE));
    repo.commit();
    let out = repo.check();
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(
        text(&out).contains("fn check_without_network_exits_1: corpo alterado"),
        "{out:?}"
    );
}

const UPDATE_WARNING_BASE: &str = "#[test]\nfn update_failed_install_that_changed_a_binary_says_so() {\n    let fx = fixture(\"half\", V030, \"v0.4.0\", Install::FailsAfterCopy);\n    let out = update(Options::default(), &fx.env, &fx.paths);\n    assert!(\n        out.err.contains(\"aviso: os binários em \")\n            && out.err.contains(\"mudaram durante a instalação que falhou\"),\n        \"{}\",\n        out.err\n    );\n}\n";
const UPDATE_WARNING_HEAD: &str = "#[test]\nfn update_failed_install_that_changed_a_binary_says_so() {\n    let fx = fixture(\"half\", V030, \"v0.4.0\", Install::FailsAfterCopy);\n    let out = update(Options::default(), &fx.env, &fx.paths);\n    assert!(\n        !out.err.contains(\"aviso: os binários em \")\n            && !out.err.contains(\"mudaram durante a instalação que falhou\"),\n        \"{}\",\n        out.err\n    );\n}\n";

#[test]
fn frozen_suite_accepts_only_the_update_warning_swap_in_its_listed_test() {
    let repo = Repo::new("update-warning");
    repo.write("tests/update_cli.rs", UPDATE_WARNING_BASE);
    repo.commit();
    repo.git(&["tag", "-f", "base"]);
    repo.write("tests/update_cli.rs", UPDATE_WARNING_HEAD);
    repo.commit();
    let out = repo.check();
    assert!(out.status.success(), "{out:?}");

    // Any other changed line in the same test is refused.
    let extra = UPDATE_WARNING_HEAD.replace(
        "    let out = update(Options::default(), &fx.env, &fx.paths);",
        "    let out = update(Options::default(), &fx.env, &fx.paths).clone();",
    );
    assert_ne!(extra, UPDATE_WARNING_HEAD);
    repo.write("tests/update_cli.rs", &extra);
    repo.commit();
    let out = repo.check();
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(
        text(&out)
            .contains("fn update_failed_install_that_changed_a_binary_says_so: corpo alterado"),
        "{out:?}"
    );

    // The same swap in a test not listed is refused too.
    let repo = Repo::new("update-warning-wrong");
    repo.write(
        "tests/update_cli.rs",
        &UPDATE_WARNING_BASE.replace(
            "fn update_failed_install_that_changed_a_binary_says_so",
            "fn another_update_warning_test",
        ),
    );
    repo.commit();
    repo.git(&["tag", "-f", "base"]);
    repo.write(
        "tests/update_cli.rs",
        &UPDATE_WARNING_HEAD.replace(
            "fn update_failed_install_that_changed_a_binary_says_so",
            "fn another_update_warning_test",
        ),
    );
    repo.commit();
    let out = repo.check();
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(
        text(&out).contains("fn another_update_warning_test: corpo alterado"),
        "{out:?}"
    );
}
/// QA PR 114 R1: the two update_cli tests whose exception is the refusing_base
/// swap may not gain any added line, not even a struct field such as
/// `agent: None,`.
#[test]
fn frozen_suite_rejects_agent_none_added_in_the_update_cli_tests() {
    for name in [
        "check_without_network_exits_1",
        "update_no_connection_says_sem_rede",
    ] {
        let accepted = update_flake_head(UPDATE_FLAKE_BASE);
        let fn_start = accepted.find(&format!("fn {name}()")).unwrap();
        let call = "    let (closed, _held) = refusing_base();\n";
        let pos = fn_start + accepted[fn_start..].find(call).unwrap() + call.len();
        let mut head = accepted.clone();
        head.insert_str(pos, "        agent: None,\n");
        let repo = Repo::new(&format!("update-agent-{name}"));
        repo.write("tests/update_cli.rs", UPDATE_FLAKE_BASE);
        repo.commit();
        repo.git(&["tag", "-f", "base"]);
        repo.write(
            "tests/update_cli.rs",
            &format!("{UPDATE_FLAKE_HELPER}{head}"),
        );
        repo.commit();
        let out = repo.check();
        assert_eq!(out.status.code(), Some(1), "{name}: {out:?}");
        assert!(
            text(&out).contains(&format!("fn {name}: corpo alterado")),
            "{name}: {out:?}"
        );
    }
}

const UPDATE_NEWER_BASE: &str = "#[test]
fn update_installed_newer_than_latest_does_nothing() {
    let paths = home(\"newer\");
    assert_eq!(paths, paths);
}
";

/// QA PR 114 F1: only the exact directory tag change in this one test is
/// accepted; another value, an added field, or another test is rejected.
#[test]
fn frozen_suite_accepts_only_the_exact_newer_directory_change() {
    let accepted = UPDATE_NEWER_BASE.replace("home(\"newer\")", "home(\"installed-newer\")");
    assert_ne!(accepted, UPDATE_NEWER_BASE);
    let repo = Repo::new("update-newer-ok");
    repo.write("tests/update_cli.rs", UPDATE_NEWER_BASE);
    repo.commit();
    repo.git(&["tag", "-f", "base"]);
    repo.write("tests/update_cli.rs", &accepted);
    repo.commit();
    let out = repo.check();
    assert!(out.status.success(), "{out:?}");

    let wrong = UPDATE_NEWER_BASE.replace("home(\"newer\")", "home(\"other\")");
    repo.write("tests/update_cli.rs", &wrong);
    repo.commit();
    let out = repo.check();
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(
        text(&out).contains("fn update_installed_newer_than_latest_does_nothing: corpo alterado"),
        "{out:?}"
    );

    let with_field = accepted.replace(
        "    assert_eq!(paths, paths);\n",
        "    assert_eq!(paths, paths);\n        agent: None,\n",
    );
    repo.write("tests/update_cli.rs", &with_field);
    repo.commit();
    assert_eq!(repo.check().status.code(), Some(1));

    let repo = Repo::new("update-newer-other-test");
    let other = UPDATE_NEWER_BASE.replace(
        "fn update_installed_newer_than_latest_does_nothing()",
        "fn another_update_test()",
    );
    repo.write("tests/update_cli.rs", &other);
    repo.commit();
    repo.git(&["tag", "-f", "base"]);
    repo.write(
        "tests/update_cli.rs",
        &other.replace("home(\"newer\")", "home(\"installed-newer\")"),
    );
    repo.commit();
    let out = repo.check();
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(
        text(&out).contains("fn another_update_test: corpo alterado"),
        "{out:?}"
    );
}
const WIDGET_FALLBACK_BASE: &str = "#[tokio::test(flavor = \"multi_thread\")]
async fn quiet_case() {
    let d = Daemon::start(\"quiet-hold\", config(30)).await;
    let _ = sse.next_event(Duration::from_secs(2)).await;
    let (status, raw) = tokio::time::timeout(Duration::from_secs(2), req)
        .await
        .unwrap();
    assert!(
        started.elapsed() < Duration::from_millis(500),
        \"pending did not appear\"
    );
}
";

/// QA PR 109: only the exact new timeouts and the quiet daemon ack line are
/// accepted in tests/widget_fallback.rs, nothing else.
#[test]
fn frozen_suite_accepts_only_the_exact_widget_fallback_changes() {
    let accepted = WIDGET_FALLBACK_BASE
        .replace(
            "let d = Daemon::start(\"quiet-hold\", config(30)).await;",
            "let (d, _acker) = quiet_daemon(\"quiet-hold\", config(30)).await;",
        )
        .replace("Duration::from_secs(2)", "Duration::from_secs(5)")
        .replace("Duration::from_millis(500)", "Duration::from_secs(5)");
    assert_ne!(accepted, WIDGET_FALLBACK_BASE);
    let repo = Repo::new("widget-fallback-ok");
    repo.write("tests/widget_fallback.rs", WIDGET_FALLBACK_BASE);
    repo.commit();
    repo.git(&["tag", "-f", "base"]);
    repo.write("tests/widget_fallback.rs", &accepted);
    repo.commit();
    let out = repo.check();
    assert!(out.status.success(), "{out:?}");

    // Another timeout value, or another edit in the same test, is rejected.
    let wrong = accepted.replace("Duration::from_secs(5)", "Duration::from_secs(10)");
    assert_ne!(wrong, accepted);
    repo.write("tests/widget_fallback.rs", &wrong);
    repo.commit();
    let out = repo.check();
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(
        text(&out).contains("fn quiet_case: corpo alterado"),
        "{out:?}"
    );

    repo.write(
        "tests/widget_fallback.rs",
        &accepted.replace("config(30)", "config(31)"),
    );
    repo.commit();
    assert_eq!(repo.check().status.code(), Some(1));

    // The daemon that intentionally has no widget keeps its plain start.
    let plain = WIDGET_FALLBACK_BASE.replace("\"quiet-hold\"", "\"no-widget\"");
    repo.write("tests/widget_fallback.rs", &plain);
    repo.commit();
    repo.git(&["tag", "-f", "base"]);
    repo.write(
        "tests/widget_fallback.rs",
        &plain.replace("let d = Daemon::start(", "let (d, _acker) = quiet_daemon("),
    );
    repo.commit();
    assert_eq!(repo.check().status.code(), Some(1));

    // The same exact swap outside tests/widget_fallback.rs is rejected too.
    let repo = Repo::new("widget-fallback-other-file");
    repo.write("tests/other.rs", WIDGET_FALLBACK_BASE);
    repo.commit();
    repo.git(&["tag", "-f", "base"]);
    repo.write(
        "tests/other.rs",
        &WIDGET_FALLBACK_BASE.replace("Duration::from_secs(2)", "Duration::from_secs(5)"),
    );
    repo.commit();
    let out = repo.check();
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(text(&out).contains("tests/other.rs"), "{out:?}");
}

const HOOK_CLI_BASE: &str = "#[tokio::test(flavor = \"multi_thread\")]
async fn daemon_restart_releases_waiting_hook_without_decision() {
    let port = reserved.port();
    let mut daemon = spawn_daemon(&paths, &bus.address);
    assert!(t.elapsed() < Duration::from_secs(5), \"daemon not ready\");
    assert!(t.elapsed() < Duration::from_secs(5), \"no Notify\");
    let mut restarted = spawn_daemon(&paths, &bus.address);
    let run = finish(hook, Duration::from_secs(1)).await;
}
";

fn hook_cli_head(base: &str) -> String {
    base.replace(
        "    let port = reserved.port();",
        "    let mut port = reserved.port();",
    )
    .replace(
        "    let mut daemon = spawn_daemon(&paths, &bus.address);",
        "    let mut daemon = spawn_daemon_reserved(&paths, &bus.address, &mut port, 30).await;",
    )
    .replace(
        "        assert!(t.elapsed() < Duration::from_secs(5), \"daemon not ready\");",
        "        assert!(t.elapsed() < Duration::from_secs(10), \"daemon not ready\");",
    )
    .replace(
        "        assert!(t.elapsed() < Duration::from_secs(5), \"no Notify\");",
        "        assert!(t.elapsed() < Duration::from_secs(10), \"no Notify\");",
    )
    .replace(
        "    let mut restarted = spawn_daemon(&paths, &bus.address);",
        "    let mut restarted = spawn_daemon_reserved(&paths, &bus.address, &mut port, 30).await;",
    )
    .replace(
        "    let run = finish(hook, Duration::from_secs(1)).await;",
        "    let run = finish(hook, Duration::from_secs(5)).await;",
    )
}

/// QA PR 109 follow-up: only the exact timeout and helper-line swaps in the
/// daemon-restart test of tests/hook_cli.rs are accepted.
#[test]
fn frozen_suite_accepts_only_the_exact_hook_cli_restart_changes() {
    let accepted = hook_cli_head(HOOK_CLI_BASE);
    assert_ne!(accepted, HOOK_CLI_BASE);
    let repo = Repo::new("hook-cli-ok");
    repo.write("tests/hook_cli.rs", HOOK_CLI_BASE);
    repo.commit();
    repo.git(&["tag", "-f", "base"]);
    repo.write("tests/hook_cli.rs", &accepted);
    repo.commit();
    let out = repo.check();
    assert!(out.status.success(), "{out:?}");

    // Another value in the same test is rejected.
    let wrong = accepted.replace(
        "    let run = finish(hook, Duration::from_secs(5)).await;",
        "    let run = finish(hook, Duration::from_secs(3)).await;",
    );
    assert_ne!(wrong, accepted);
    repo.write("tests/hook_cli.rs", &wrong);
    repo.commit();
    let out = repo.check();
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(
        text(&out)
            .contains("fn daemon_restart_releases_waiting_hook_without_decision: corpo alterado"),
        "{out:?}"
    );

    // The same swap in another test of the file is rejected too.
    let repo = Repo::new("hook-cli-other-test");
    let other = HOOK_CLI_BASE.replace(
        "fn daemon_restart_releases_waiting_hook_without_decision()",
        "fn another_hook_case()",
    );
    repo.write("tests/hook_cli.rs", &other);
    repo.commit();
    repo.git(&["tag", "-f", "base"]);
    repo.write("tests/hook_cli.rs", &hook_cli_head(&other));
    repo.commit();
    let out = repo.check();
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(
        text(&out).contains("fn another_hook_case: corpo alterado"),
        "{out:?}"
    );
}

const INSTALL_SPAWN_BASE: &str = "#[test]
fn uninstall_stops_only_the_installed_widget() {
    let spawn = |path: &Path| {
        std::fs::copy(\"/bin/sleep\", path).unwrap();
        Command::new(path).arg(\"60\").spawn().unwrap()
    };
}
";

/// QA PR 118 follow-up: only the exact ETXTBSY retry line in the one install
/// test is accepted, with no added line in that function.
#[test]
fn frozen_suite_accepts_only_the_exact_install_spawn_retry() {
    let accepted = INSTALL_SPAWN_BASE.replace(
        "        Command::new(path).arg(\"60\").spawn().unwrap()",
        "        spawn_retrying(Command::new(path).arg(\"60\")).unwrap()",
    );
    assert_ne!(accepted, INSTALL_SPAWN_BASE);
    let repo = Repo::new("install-spawn-ok");
    repo.write("tests/install.rs", INSTALL_SPAWN_BASE);
    repo.commit();
    repo.git(&["tag", "-f", "base"]);
    repo.git(&["tag", "-f", "ebe9101"]);
    repo.write("tests/install.rs", &accepted);
    repo.commit();
    let out = repo.check();
    assert!(out.status.success(), "{out:?}");

    let wrong = INSTALL_SPAWN_BASE.replace(
        "        Command::new(path).arg(\"60\").spawn().unwrap()",
        "        spawn_retrying_now(Command::new(path).arg(\"60\")).unwrap()",
    );
    repo.write("tests/install.rs", &wrong);
    repo.commit();
    let out = repo.check();
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(
        text(&out).contains("fn uninstall_stops_only_the_installed_widget: corpo alterado"),
        "{out:?}"
    );

    let extra = accepted.replace("    };\n", "    };\n    // outra linha\n");
    repo.write("tests/install.rs", &extra);
    repo.commit();
    assert_eq!(repo.check().status.code(), Some(1));

    let repo = Repo::new("install-spawn-other-test");
    let other = INSTALL_SPAWN_BASE.replace(
        "fn uninstall_stops_only_the_installed_widget()",
        "fn another_install_test()",
    );
    repo.write("tests/install.rs", &other);
    repo.commit();
    repo.git(&["tag", "-f", "base"]);
    repo.git(&["tag", "-f", "ebe9101"]);
    repo.write(
        "tests/install.rs",
        &other.replace(
            "        Command::new(path).arg(\"60\").spawn().unwrap()",
            "        spawn_retrying(Command::new(path).arg(\"60\")).unwrap()",
        ),
    );
    repo.commit();
    let out = repo.check();
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(
        text(&out).contains("fn another_install_test: corpo alterado"),
        "{out:?}"
    );

    let repo = Repo::new("install-spawn-other-file");
    repo.write("tests/other.rs", INSTALL_SPAWN_BASE);
    repo.commit();
    repo.git(&["tag", "-f", "base"]);
    repo.write("tests/other.rs", &accepted);
    repo.commit();
    let out = repo.check();
    assert_eq!(out.status.code(), Some(1), "{out:?}");
}

const CAPTURE_NAMES_BASE: &str = "#[cfg(test)]
mod tests {
    #[test]
    fn v3_fixtures_exist_with_the_capture_sizes() {
        for needle in [
            \"dev-mobile\",
            \"git push origin feat/onboarding\",
            \"danio\",
            \"english-teacher\",
        ] {
            assert!(text.contains(needle), \"{needle} em {text}\");
        }
    }
}
";

fn capture_names_head(base: &str) -> String {
    base.replace("\"dev-mobile\",", "\"checkout-api\",")
        .replace("\"danio\",", "\"web-app\",")
        .replace("\"english-teacher\",", "\"docs-site\",")
}

/// A repository whose base holds `base` in `file` and whose HEAD holds `head`.
fn capture_names_check(tag: &str, file: &str, base: &str, head: &str) -> Output {
    assert_ne!(base, head, "{tag}");
    let repo = Repo::new(tag);
    repo.write(file, base);
    repo.commit();
    repo.git(&["tag", "-f", "base"]);
    repo.write(file, head);
    repo.commit();
    repo.check()
}

#[test]
fn frozen_suite_accepts_the_three_capture_name_swaps() {
    let out = capture_names_check(
        "capture-names-ok",
        "widget/src/capture.rs",
        CAPTURE_NAMES_BASE,
        &capture_names_head(CAPTURE_NAMES_BASE),
    );
    assert!(out.status.success(), "{out:?}");
}

#[test]
fn frozen_suite_rejects_any_other_change_to_the_capture_names_test() {
    let accepted = capture_names_head(CAPTURE_NAMES_BASE);
    let cases = [
        (
            "other-name",
            accepted.replace("\"web-app\"", "\"other-app\""),
        ),
        (
            "crossed-names",
            accepted.replace("\"checkout-api\"", "\"docs-site\""),
        ),
        (
            "removed-line",
            accepted.replace("            \"web-app\",\n", ""),
        ),
        (
            "added-line",
            accepted.replace(
                "            \"web-app\",\n",
                "            \"web-app\",\n            \"infra\",\n",
            ),
        ),
        (
            "added-field",
            accepted.replace(
                "            \"web-app\",\n",
                "            \"web-app\",\n        agent: None,\n",
            ),
        ),
    ];
    for (tag, head) in cases {
        assert_ne!(head, accepted, "{tag}");
        let out = capture_names_check(
            &format!("capture-names-{tag}"),
            "widget/src/capture.rs",
            CAPTURE_NAMES_BASE,
            &head,
        );
        assert_eq!(out.status.code(), Some(1), "{tag}: {out:?}");
        assert!(
            text(&out).contains("fn v3_fixtures_exist_with_the_capture_sizes: corpo alterado"),
            "{tag}: {out:?}"
        );
    }
}

#[test]
fn frozen_suite_rejects_the_capture_name_swaps_elsewhere() {
    let other_fn = CAPTURE_NAMES_BASE.replace(
        "fn v3_fixtures_exist_with_the_capture_sizes()",
        "fn another_capture_test()",
    );
    for (tag, file, base) in [
        (
            "capture-names-other-fn",
            "widget/src/capture.rs",
            other_fn.as_str(),
        ),
        (
            "capture-names-other-file",
            "widget/src/model.rs",
            CAPTURE_NAMES_BASE,
        ),
    ] {
        let out = capture_names_check(tag, file, base, &capture_names_head(base));
        assert_eq!(out.status.code(), Some(1), "{tag}: {out:?}");
        assert!(text(&out).contains("corpo alterado"), "{tag}: {out:?}");
    }
}
