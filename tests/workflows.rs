//! What the GitHub workflows may do, read from the files (PROD-06, PROD-07).

use std::path::Path;

fn workflow(name: &str) -> String {
    std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(".github/workflows")
            .join(name),
    )
    .unwrap()
}

/// Every third-party action is pinned to a commit, not to a movable tag.
fn assert_actions_are_pinned(text: &str) {
    let uses: Vec<_> = text
        .lines()
        .filter_map(|l| {
            l.trim_start()
                .trim_start_matches("- ")
                .strip_prefix("uses: ")
        })
        .collect();
    assert!(!uses.is_empty());
    for action in uses {
        let reference = action.split_whitespace().next().unwrap();
        let sha = reference.rsplit('@').next().unwrap();
        assert!(
            sha.len() == 40 && sha.chars().all(|c| c.is_ascii_hexdigit()),
            "{action}"
        );
    }
}

#[test]
fn ci_runs_on_pull_requests_and_cannot_publish() {
    let text = workflow("ci.yml");
    assert!(text.contains("on:\n  pull_request:\n    branches: [main]\n"));
    assert!(!text.contains("push:"), "{text}");
    assert!(text.contains("permissions:\n  contents: read\n"));
    for forbidden in ["write", "gh release", "secrets."] {
        assert!(!text.contains(forbidden), "{forbidden}");
    }
    for step in [
        "dev/cargo build --workspace --all-targets --locked",
        "dev/cargo clippy --workspace --all-targets --locked -- -D warnings",
        "dev/cargo fmt --all --check",
        "dev/cargo test --workspace --all-targets --locked",
        "dev/package.sh",
        "dev/accept.sh",
    ] {
        assert!(text.contains(step), "{step}");
    }
    assert_actions_are_pinned(&text);
}

#[test]
fn ci_runs_the_acceptance_test() {
    let text = workflow("ci.yml");
    let package = text.find("run: dev/package.sh").unwrap();
    let accept = text.find("run: dev/accept.sh").unwrap();
    assert!(
        package < accept,
        "the acceptance runs on the package just built"
    );
}
