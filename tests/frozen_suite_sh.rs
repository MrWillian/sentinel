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
