//! Bridge from Claude Code hooks to the daemon (design: hook).
//!
//! Never fails for Claude Code: any error means no stdout and exit code 0, so
//! Claude Code falls back to its own dialog (RF-08, RNF-01).

pub mod translate;

use crate::config::{Config, Paths};
use crate::portcheck::{self, Ownership};
use crate::procinfo::{ProcId, ProcRoot};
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
    let _ = forward(
        stdin,
        stdout,
        paths,
        cfg,
        check,
        ProcRoot::system(),
        std::process::id(),
    );
    0
}

/// The `claude` process this hook belongs to: the hook is its descendant, so the
/// chain exists while it runs. `env`, `timeout` and `mise` are not shells
/// either, hence the positive `comm == "claude"` criterion (AD-028).
pub fn own_claude(proc_root: &ProcRoot, self_pid: u32) -> Option<ProcId> {
    proc_root.find_claude(self_pid)
}

fn forward(
    mut stdin: impl Read,
    mut stdout: impl Write,
    paths: &Paths,
    cfg: &Config,
    check: impl FnOnce(u16) -> io::Result<Ownership>,
    proc_root: ProcRoot,
    self_pid: u32,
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
    let claude = own_claude(&proc_root, self_pid);
    let claude_pid = claude.map(|id| id.pid);
    let claude_starttime = claude.map(|id| id.starttime);
    match input.hook_event_name.as_str() {
        "PermissionRequest" => {
            ureq::AgentBuilder::new()
                .timeout(HEALTH_TIMEOUT)
                .build()
                .get(&format!("{base}/v1/health"))
                .set("Authorization", &auth)
                .call()
                .ok()?;
            let body = serde_json::to_string(&translate::permission_body(
                &input,
                claude_pid,
                claude_starttime,
            ))
            .ok()?;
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
            let body =
                serde_json::to_string(&translate::event_body(&input, claude_pid, claude_starttime))
                    .ok()?;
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
    use crate::procinfo::fake::{drop_tree, proc_tree};
    use std::io::{BufRead, BufReader};
    use std::net::{TcpListener, TcpStream};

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

    /// A stubbed daemon on a free port that records the body of each POST and
    /// answers `decision: deny`. Returns the port and a receiver of bodies.
    fn recording_daemon() -> (u16, std::sync::mpsc::Receiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else { break };
                let tx = tx.clone();
                std::thread::spawn(move || serve(stream, &tx));
            }
        });
        (port, rx)
    }

    fn serve(stream: TcpStream, bodies: &std::sync::mpsc::Sender<String>) {
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut first = String::new();
        if reader.read_line(&mut first).is_err() || first.is_empty() {
            return;
        }
        let path = first.split(' ').nth(1).unwrap_or("").to_string();
        let mut length = 0;
        loop {
            let mut line = String::new();
            if reader.read_line(&mut line).unwrap_or(0) == 0 {
                break;
            }
            if line.trim_end().is_empty() {
                break;
            }
            if let Some((name, value)) = line.split_once(':') {
                if name.eq_ignore_ascii_case("content-length") {
                    length = value.trim().parse().unwrap_or(0);
                }
            }
        }
        let mut body = vec![0u8; length];
        if length > 0 {
            use std::io::Read;
            let _ = reader.read_exact(&mut body);
        }
        let text = if path == "/v1/permission" {
            bodies.send(String::from_utf8(body).unwrap()).ok();
            r#"{"decision":"deny","reason":"negado"}"#
        } else {
            "ok"
        };
        let mut stream = stream;
        let _ = write!(
            stream,
            "HTTP/1.1 200 X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
            text.len()
        );
    }

    fn forward_with_proc(tag: &str, proc_root: &ProcRoot, self_pid: u32) -> String {
        let (port, bodies) = recording_daemon();
        let paths = temp_paths(tag);
        std::fs::create_dir_all(&paths.config_dir).unwrap();
        std::fs::write(paths.token_file(), "test-token").unwrap();
        let cfg = Config {
            port,
            timeout_secs: 1,
            session_ttl_mins: 60,
        };
        let mut stdout = Vec::new();
        forward(
            PERMISSION.as_bytes(),
            &mut stdout,
            &paths,
            &cfg,
            |_| Ok(Ownership::Mine),
            proc_root.clone(),
            self_pid,
        )
        .expect("forward");
        let body = bodies
            .recv_timeout(Duration::from_secs(5))
            .expect("daemon saw no permission body");
        let _ = std::fs::remove_dir_all(&paths.home);
        body
    }

    /// The hook is `sh` under `mise` under `env` under `claude`: the pid and the
    /// starttime that travel are the `claude` ones, not the parent (`env`).
    #[test]
    fn the_body_carries_the_claude_pid_and_starttime_from_the_chain() {
        let root = proc_tree(
            "chain",
            &[
                (900, "sh", 901, 11),
                (901, "mise", 902, 12),
                (902, "env", 903, 13),
                (903, "claude", 1, 4444),
            ],
        );
        let body: serde_json::Value =
            serde_json::from_str(&forward_with_proc("chain", &root, 900)).unwrap();
        assert_eq!(body["claude_pid"], 903);
        assert_eq!(body["claude_starttime"], 4444);
        drop_tree(&root);
    }

    /// No `claude` anywhere in the chain: the body says so, and the daemon will
    /// leave the session without a pid, so `Abrir` only shows the notice.
    #[test]
    fn a_chain_without_claude_sends_no_pid() {
        let root = proc_tree(
            "no-claude",
            &[
                (910, "sh", 911, 21),
                (911, "mise", 912, 22),
                (912, "timeout", 1, 23),
            ],
        );
        let body: serde_json::Value =
            serde_json::from_str(&forward_with_proc("no-claude", &root, 910)).unwrap();
        assert!(body.get("claude_pid").map(|v| v.is_null()).unwrap_or(true));
        assert!(body
            .get("claude_starttime")
            .map(|v| v.is_null())
            .unwrap_or(true));
        drop_tree(&root);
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
