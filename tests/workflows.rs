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

/// The text of one job: from its `  name:` line to the next job or the end.
fn job<'a>(text: &'a str, name: &str) -> &'a str {
    let start = text
        .find(&format!("\n  {name}:\n"))
        .unwrap_or_else(|| panic!("{name}"))
        + 1;
    let rest = &text[start..];
    // A job header is indented by two spaces; its contents by four or more.
    let mut offset = 0;
    for (i, line) in rest.lines().enumerate() {
        if i > 0 && line.starts_with("  ") && !line.starts_with("   ") && line.ends_with(':') {
            return &rest[..offset];
        }
        offset += line.len() + 1;
    }
    rest
}

#[test]
fn release_publishes_only_after_version_and_acceptance() {
    let text = workflow("release.yml");
    assert!(
        text.contains("on:\n  push:\n    tags: ['v*.*.*']\n"),
        "{text}"
    );
    // No write permission by default; only the publishing job gets it.
    assert!(text.contains("\npermissions:\n  contents: read\n"));
    assert_eq!(text.matches("contents: write").count(), 1);
    let publish = job(&text, "publish");
    assert!(publish.contains("contents: write"));
    assert!(publish.contains("gh release create"));
    assert!(publish.contains("needs: build"), "{publish}");
    let build = job(&text, "build");
    assert!(!build.contains("write") && !build.contains("gh release"));
    // Version first, then package, then acceptance, in the job the publisher waits for.
    let at = |needle: &str| build.find(needle).unwrap_or_else(|| panic!("{needle}"));
    assert!(at("dev/check-version.sh \"$GITHUB_REF_NAME\"") < at("dev/package.sh"));
    assert!(at("dev/package.sh") < at("dev/accept.sh"));
    assert_actions_are_pinned(&text);
}
