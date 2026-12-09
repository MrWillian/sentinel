//! The repository is Apache-2.0 (PROD-43).

use std::path::Path;

fn read(name: &str) -> String {
    std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(name)).unwrap()
}

#[test]
fn license_is_apache_2_in_file_manifests_and_readme() {
    let text = read("LICENSE");
    for part in [
        "Apache License",
        "Version 2.0, January 2004",
        "TERMS AND CONDITIONS FOR USE, REPRODUCTION, AND DISTRIBUTION",
        "END OF TERMS AND CONDITIONS",
    ] {
        assert!(text.contains(part), "LICENSE lacks {part}");
    }
    for manifest in ["Cargo.toml", "widget/Cargo.toml"] {
        assert!(
            read(manifest)
                .lines()
                .any(|l| l == "license = \"Apache-2.0\""),
            "{manifest}"
        );
    }
    assert!(read("README.md").contains("[Apache-2.0](LICENSE)"));
}
