//! Bridge from Claude Code hooks to the daemon (design: hook).
//!
//! Never fails for Claude Code: any error means no stdout and exit code 0, so
//! Claude Code falls back to its own dialog (RF-08, RNF-01).

pub mod translate;

use crate::config::{Config, Paths};
use crate::portcheck::{self, Ownership};
use crate::protocol::{DecisionResponse, HookInput};
use crate::token;
use std::io::{self, Read, Write};
use std::time::Duration;

/// Budget for the daemon health check before a permission request.
const HEALTH_TIMEOUT: Duration = Duration::from_millis(200);
/// Total budget of `POST /v1/event`, so the hook ends within 100 ms (RNF-02).
const EVENT_TIMEOUT: Duration = Duration::from_millis(80);

/// Reads the hook JSON from `stdin`, talks to the daemon and writes the hook
/// output to `stdout`. Always returns 0.
pub fn run(stdin: impl Read, stdout: impl Write, paths: &Paths, cfg: &Config) -> i32 {
    run_with(stdin, stdout, paths, cfg, portcheck::check)
}

fn run_with(
    stdin: impl Read,
    stdout: impl Write,
    paths: &Paths,
    cfg: &Config,
    check: impl FnOnce(u16) -> io::Result<Ownership>,
) -> i32 {
    let _ = forward(stdin, stdout, paths, cfg, check);
    0
}

fn forward(
    mut stdin: impl Read,
    mut stdout: impl Write,
    paths: &Paths,
    cfg: &Config,
    check: impl FnOnce(u16) -> io::Result<Ownership>,
) -> Option<()> {
    // AD-008: uid of the LISTEN socket, then connect. If the daemon dies in
    // that window another uid can bind the port; Unix sockets were out of scope.
    match check(cfg.port) {
        Ok(Ownership::Mine) => {}
        _ => return None,
    }
    let mut raw = String::new();
    stdin.read_to_string(&mut raw).ok()?;
    let input: HookInput = serde_json::from_str(&raw).ok()?;
    let auth = format!("Bearer {}", token::read(paths).ok()?);
    let base = format!("http://127.0.0.1:{}", cfg.port);
    let claude_pid = Some(std::os::unix::process::parent_id());
    match input.hook_event_name.as_str() {
        "PermissionRequest" => {
            ureq::AgentBuilder::new()
                .timeout(HEALTH_TIMEOUT)
                .build()
                .get(&format!("{base}/v1/health"))
                .set("Authorization", &auth)
                .call()
                .ok()?;
            let body =
                serde_json::to_string(&translate::permission_body(&input, claude_pid)).ok()?;
            let resp = ureq::AgentBuilder::new()
                .timeout_connect(HEALTH_TIMEOUT)
                .timeout_read(Duration::from_secs(cfg.timeout_secs + 5))
                .build()
                .post(&format!("{base}/v1/permission"))
                .set("Authorization", &auth)
                .set("Content-Type", "application/json")
                .send_string(&body)
                .ok()?;
            let decision: DecisionResponse =
                serde_json::from_str(&resp.into_string().ok()?).ok()?;
            let out = translate::permission_output(&decision, &input)?;
            writeln!(stdout, "{out}").ok()?;
            stdout.flush().ok()
        }
        "Stop" | "Notification" | "UserPromptSubmit" => {
            let body = serde_json::to_string(&translate::event_body(&input, claude_pid)).ok()?;
            ureq::AgentBuilder::new()
                .timeout(EVENT_TIMEOUT)
                .build()
                .post(&format!("{base}/v1/event"))
                .set("Authorization", &auth)
                .set("Content-Type", "application/json")
                .send_string(&body)
                .ok()
                .map(|_| ())
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Paths;
    use std::net::TcpListener;

    const PERMISSION: &str = include_str!("../tests/fixtures/permission_request.json");

    fn temp_paths(tag: &str) -> Paths {
        let root = std::env::temp_dir().join(format!("sentinel-hook-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        Paths::from_vars(Some(root.to_str().unwrap()), None, None)
    }

    fn run_stubbed(
        tag: &str,
        check: impl FnOnce(u16) -> io::Result<Ownership>,
    ) -> (i32, String, usize) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let paths = temp_paths(tag);
        std::fs::create_dir_all(&paths.config_dir).unwrap();
        std::fs::write(paths.token_file(), "test-token").unwrap();
        let cfg = Config {
            port,
            timeout_secs: 1,
            session_ttl_mins: 60,
        };
        let mut stdout = Vec::new();
        let code = run_with(PERMISSION.as_bytes(), &mut stdout, &paths, &cfg, check);
        let hits = match listener.accept() {
            Ok(_) => 1,
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => 0,
            Err(e) => panic!("{e}"),
        };
        let _ = std::fs::remove_dir_all(&paths.home);
        (code, String::from_utf8(stdout).unwrap(), hits)
    }

    #[test]
    fn hook_skips_daemon_owned_by_other_uid() {
        for (tag, result) in [("other", Ownership::Other), ("absent", Ownership::Absent)] {
            let (code, stdout, hits) = run_stubbed(tag, |_| Ok(result));
            assert_eq!(code, 0, "{result:?}");
            assert_eq!(stdout, "", "{result:?}");
            assert_eq!(hits, 0, "{result:?}");
        }
    }

    #[test]
    fn hook_follows_when_listener_is_mine() {
        let (code, _stdout, hits) = run_stubbed("mine", |_| Ok(Ownership::Mine));
        assert_eq!(code, 0);
        assert!(hits >= 1, "Mine must open a connection to the daemon port");
    }

    #[test]
    fn hook_skips_daemon_when_proc_net_tcp_unreadable() {
        let (code, stdout, hits) = run_stubbed("unreadable", |_| {
            Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "/proc/net/tcp",
            ))
        });
        assert_eq!(code, 0);
        assert_eq!(stdout, "");
        assert_eq!(hits, 0);
    }
}
