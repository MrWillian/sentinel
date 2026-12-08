//! `dev/check-version.sh`: a release tag equals the version of both manifests (PROD-05).

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU32, Ordering};

fn fixture(root_version: &str, widget_version: &str) -> PathBuf {
    static N: AtomicU32 = AtomicU32::new(0);
    let root = std::env::temp_dir().join(format!(
        "sentinel-check-version-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("dev")).unwrap();
    std::fs::create_dir_all(root.join("widget")).unwrap();
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("dev/check-version.sh"),
        root.join("dev/check-version.sh"),
    )
    .unwrap();
    // A dependency with its own version line must not be read as the package version.
    for (file, version) in [
        ("Cargo.toml", root_version),
        ("widget/Cargo.toml", widget_version),
    ] {
        std::fs::write(
            root.join(file),
            format!(
                "[package]\nname = \"x\"\nversion = \"{version}\"\n\n[dependencies.y]\nversion = \"9.9.9\"\n"
            ),
        )
        .unwrap();
    }
    root
}

fn run(root: &Path, args: &[&str]) -> Output {
    Command::new("/bin/dash")
        .arg(root.join("dev/check-version.sh"))
        .args(args)
        .current_dir(std::env::temp_dir())
        .output()
        .unwrap()
}

#[test]
fn check_version_accepts_the_tag_of_both_manifests() {
    let root = fixture("1.2.3", "1.2.3");
    let out = run(&root, &["v1.2.3"]);
    assert!(out.status.success(), "{out:?}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn check_version_rejects_a_tag_that_differs_from_either_manifest() {
    for (root_version, widget_version, culprit) in [
        ("1.2.4", "1.2.3", "Cargo.toml"),
        ("1.2.3", "1.2.4", "widget/Cargo.toml"),
    ] {
        let root = fixture(root_version, widget_version);
        let out = run(&root, &["v1.2.3"]);
        assert!(!out.status.success(), "{culprit}: {out:?}");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            err.contains(&format!("{culprit} tem a versão 1.2.4")),
            "{err}"
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}

#[test]
fn check_version_rejects_a_malformed_tag() {
    let root = fixture("1.2.3", "1.2.3");
    for args in [
        &["1.2.3"][..],
        &["v1.2"],
        &["v1.2.3-rc1"],
        &["release"],
        &[],
    ] {
        let out = run(&root, args);
        assert!(!out.status.success(), "{args:?}: {out:?}");
    }
    let _ = std::fs::remove_dir_all(&root);
}
