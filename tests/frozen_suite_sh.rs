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

const WIDGET_SPAWN_BASE: &str = "#[test]\nfn uninstall_stops_only_the_installed_widget() {\n    let spawn = |path: &Path| {\n        std::fs::copy(\"/bin/sleep\", path).unwrap();\n        Command::new(path).arg(\"60\").spawn().unwrap()\n    };\n}\n";
const WIDGET_SPAWN_HEAD: &str = "#[test]\nfn uninstall_stops_only_the_installed_widget() {\n    let spawn = |path: &Path| {\n        std::fs::copy(\"/bin/sleep\", path).unwrap();\n        spawn_exec(path)\n    };\n}\n";

#[test]
fn frozen_suite_accepts_only_the_widget_spawn_retry_swap_in_its_listed_test() {
    let repo = Repo::new("widget-spawn");
    repo.write("tests/install.rs", WIDGET_SPAWN_BASE);
    repo.commit();
    repo.git(&["tag", "-f", "base"]);
    repo.git(&["tag", "-f", "ebe9101"]);
    repo.write("tests/install.rs", WIDGET_SPAWN_HEAD);
    repo.commit();
    let out = repo.check();
    assert!(out.status.success(), "{out:?}");

    // Any other changed line in the same test is refused.
    let extra = WIDGET_SPAWN_HEAD.replace(
        "        std::fs::copy(\"/bin/sleep\", path).unwrap();",
        "        std::fs::copy(\"/bin/true\", path).unwrap();",
    );
    repo.write("tests/install.rs", &extra);
    repo.commit();
    let out = repo.check();
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(
        text(&out).contains("fn uninstall_stops_only_the_installed_widget: corpo alterado"),
        "{out:?}"
    );

    // The same swap in a test not listed is refused too.
    let repo = Repo::new("widget-spawn-wrong");
    repo.write(
        "tests/install.rs",
        &WIDGET_SPAWN_BASE.replace(
            "fn uninstall_stops_only_the_installed_widget",
            "fn another_widget_spawn_test",
        ),
    );
    repo.commit();
    repo.git(&["tag", "-f", "base"]);
    repo.git(&["tag", "-f", "ebe9101"]);
    repo.write(
        "tests/install.rs",
        &WIDGET_SPAWN_HEAD.replace(
            "fn uninstall_stops_only_the_installed_widget",
            "fn another_widget_spawn_test",
        ),
    );
    repo.commit();
    let out = repo.check();
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(
        text(&out).contains("fn another_widget_spawn_test: corpo alterado"),
        "{out:?}"
    );
}
