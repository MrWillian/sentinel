//! The checks `dev/package.sh` makes on the packed binaries also fail when they should (PROD-03,
//! PROD-04).

use std::path::Path;
use std::process::Command;

#[test]
fn package_checks_reject_dynamic_binaries_and_a_newer_glibc() {
    let out = Command::new("/bin/dash")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("dev/package.sh"))
        .arg("--selftest")
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    assert!(
        String::from_utf8_lossy(&out.stdout).contains("ok selftest das conferências do pacote"),
        "{out:?}"
    );
}
