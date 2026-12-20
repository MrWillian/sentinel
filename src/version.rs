//! `sentinel version`: the installed version and the latest release (PROD-32, PROD-33).
//!
//! The only code of the binary that talks to GitHub, and only when the user runs it (PROD-34).

use crate::update::release::Version;
use std::io::Write;
use std::time::Duration;

/// Where the real command asks; tests pass a local server.
pub const API_BASE: &str = "https://api.github.com/repos/MrWillian/sentinel";
/// Where the releases are published; `sentinel update` downloads from here.
pub const RELEASES_BASE: &str = "https://github.com/MrWillian/sentinel/releases";
/// The install command, for the first install and for versions without `sentinel update`.
pub const UPDATE_COMMAND: &str =
    "wget -qO- https://raw.githubusercontent.com/MrWillian/sentinel/main/install-release.sh | sh";
/// Longest wait for GitHub.
pub const TIMEOUT: Duration = Duration::from_secs(5);

/// Prints the installed version and, when GitHub answers, the latest one. Always exits 0:
/// failing to reach GitHub is not an error. `token` only raises GitHub's rate limit; its value
/// is sent in `Authorization` and never printed.
pub fn run(api_base: &str, token: Option<&str>, timeout: Duration, mut out: impl Write) -> i32 {
    let installed = env!("CARGO_PKG_VERSION");
    let _ = writeln!(out, "Instalada: v{installed}");
    match latest(api_base, token, timeout) {
        Some(tag) => {
            let _ = writeln!(out, "Última publicada: {tag}");
            if is_newer(&tag, installed) {
                let _ = writeln!(out, "Para atualizar: sentinel update");
            }
        }
        None => {
            let _ = writeln!(out, "Não foi possível consultar a última versão no GitHub.");
        }
    }
    0
}

/// Whether `latest` is a higher X.Y.Z than `installed`; a tag that is not X.Y.Z never is.
pub(crate) fn is_newer(latest: &str, installed: &str) -> bool {
    matches!((Version::parse(latest), Version::parse(installed)), (Ok(l), Ok(i)) if l > i)
}

fn latest(api_base: &str, token: Option<&str>, timeout: Duration) -> Option<String> {
    let mut request = ureq::AgentBuilder::new()
        .timeout(timeout)
        .build()
        .get(&format!("{api_base}/releases/latest"))
        .set("Accept", "application/vnd.github+json")
        .set("User-Agent", "sentinel");
    if let Some(token) = token.filter(|t| !t.is_empty()) {
        request = request.set("Authorization", &format!("Bearer {token}"));
    }
    let body = request.call().ok()?.into_string().ok()?;
    let json: serde_json::Value = serde_json::from_str(&body).ok()?;
    json.get("tag_name")?.as_str().map(str::to_string)
}
