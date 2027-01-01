//! Bridge from Claude Code hooks to the daemon (design: hook).
//!
//! Never fails for Claude Code: any error means no stdout and exit code 0, so
//! Claude Code falls back to its own dialog (RF-08, RNF-01).

mod cursor;
mod grok;
pub mod translate;

use crate::agent::Agent;
use crate::agents::claude;
use crate::config::{Config, Paths};
use crate::portcheck::{self, Ownership};
use crate::procinfo::{ProcId, ProcRoot};
use crate::protocol::{DecisionResponse, EventBody, HookInput, SessionOrigin};
use crate::token;
use serde_json::Value;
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

/// Sent for a payload an adapter does not read. The daemon knows no such event,
/// so it warns about the agent and creates no session (AGE-13). Nothing of the
/// payload goes with it.
const UNRECOGNIZED: &str = "unrecognized";

/// The hook of the agent named by `sentinel hook --agent <nome>`. Every agent
/// fails open: it always returns 0 and never prints a decision when the daemon
/// is down.
pub fn run_agent(
    agent: Agent,
    stdin: impl Read,
    stdout: impl Write,
    paths: &Paths,
    cfg: &Config,
) -> i32 {
    match agent {
        Agent::Claude => run(stdin, stdout, paths, cfg),
        // Grok Build may import `~/.cursor/hooks.json`, and sets this in every
        // hook it runs: its own hook already reports the turn (GRK-11).
        Agent::Cursor if std::env::var_os("GROK_HOOK_EVENT").is_some() => drain(stdin),
        Agent::Cursor => {
            let _ = cursor::forward(
                stdin,
                paths,
                cfg,
                portcheck::check,
                ProcRoot::system(),
                std::process::id(),
            );
            0
        }
        Agent::Grok => {
            let _ = grok::forward(stdin, paths, cfg, portcheck::check);
            0
        }
        // opencode integrates through its plugin, not a hook.
        Agent::Opencode => drain(stdin),
    }
}

/// Reads the payload to the end, so its writer does not see a closed pipe, and
/// does nothing with it.
fn drain(mut stdin: impl Read) -> i32 {
    let _ = io::copy(&mut stdin, &mut io::sink());
    0
}

fn unrecognized(agent: Agent) -> EventBody {
    EventBody {
        session_id: String::new(),
        cwd: String::new(),
        hook_event: UNRECOGNIZED.to_string(),
        message: None,
        notification_type: None,
        last_assistant_message: None,
        transcript_path: None,
        claude_pid: None,
        claude_starttime: None,
        agent: Some(agent.wire().to_string()),
        agent_pid: None,
        agent_starttime: None,
        origin: None,
        generation_id: None,
    }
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

/// The Orca origin of the agent process, read from its environment and its
/// ancestors' (AD-048). A process whose environment cannot be read is skipped.
pub fn origin_from_chain(proc_root: &ProcRoot, agent: ProcId) -> Option<SessionOrigin> {
    // Each value takes the first non-empty one in the chain, so id and target
    // may come from different processes.
    let mut id: Option<String> = None;
    let mut target: Option<String> = None;
    let mut orca = false;
    for pid in proc_root.chain(agent.pid) {
        let path = proc_root.path().join(pid.to_string()).join("environ");
        let Ok(environ) = std::fs::read(path) else {
            continue;
        };
        for entry in environ.split(|b| *b == 0) {
            let Some(eq) = entry.iter().position(|b| *b == b'=') else {
                continue;
            };
            let (key, value) = (&entry[..eq], &entry[eq + 1..]);
            match key {
                b"ORCA_WORKTREE_ID" => {
                    orca = true;
                    if id.is_none() && !value.is_empty() {
                        id = Some(String::from_utf8_lossy(value).into_owned());
                    }
                }
                b"ORCA_PANE_KEY" => {
                    orca = true;
                    if target.is_none() && !value.is_empty() {
                        target = Some(String::from_utf8_lossy(value).into_owned());
                    }
                }
                b"ORCA_TERMINAL_HANDLE" | b"ORCA_AGENT_SESSION_ID" => orca = true,
                _ => {}
            }
        }
    }
    orca.then(|| SessionOrigin {
        kind: "orca".to_string(),
        id,
        target,
    })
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
    let payload: Value = serde_json::from_str(&raw).ok()?;
    if claude::is_foreign_payload(&payload) {
        return None;
    }
    let input: HookInput = serde_json::from_str(&raw).ok()?;
    let auth = format!("Bearer {}", token::read(paths).ok()?);
    let base = format!("http://127.0.0.1:{}", cfg.port);
    let claude = own_claude(&proc_root, self_pid);
    let claude_pid = claude.map(|id| id.pid);
    let claude_starttime = claude.map(|id| id.starttime);
    let origin = claude.and_then(|id| origin_from_chain(&proc_root, id));
    match input.hook_event_name.as_str() {
        "PermissionRequest" => {
            ureq::AgentBuilder::new()
                .timeout(HEALTH_TIMEOUT)
                .build()
                .get(&format!("{base}/v1/health"))
                .set("Authorization", &auth)
                .call()
                .ok()?;
            let body = serde_json::to_string(&translate::permission_body_with_origin(
                &input,
                claude_pid,
                claude_starttime,
                origin,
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
        "Stop" | "StopFailure" | "Notification" | "UserPromptSubmit" => {
            let body = serde_json::to_string(&translate::event_body_with_origin(
                &input,
                claude_pid,
                claude_starttime,
                origin,
            ))
            .ok()?;
            post_event(cfg, &auth, &body)
        }
        _ => None,
    }
}

/// `POST /v1/event` within the hook's budget, for every agent.
fn post_event(cfg: &Config, auth: &str, body: &str) -> Option<()> {
    ureq::AgentBuilder::new()
        .timeout(EVENT_TIMEOUT)
        .build()
        .post(&format!("http://127.0.0.1:{}/v1/event", cfg.port))
        .set("Authorization", auth)
        .set("Content-Type", "application/json")
        .send_string(body)
        .ok()
        .map(|_| ())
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

    #[test]
    fn the_chain_environment_gives_an_orca_origin() {
        let root = proc_tree(
            "origin-chain",
            &[
                (900, "sh", 901, 11),
                (901, "mise", 902, 12),
                (902, "env", 903, 13),
                (903, "claude", 904, 4444),
                (904, "bash", 1, 14),
            ],
        );
        crate::procinfo::fake::write_entry(
            &root,
            903,
            "environ",
            b"ORCA_WORKTREE_ID=repo::/p/alpha\0",
        );
        crate::procinfo::fake::write_entry(&root, 904, "environ", b"ORCA_PANE_KEY=ab-1:2f\0");
        let body: serde_json::Value =
            serde_json::from_str(&forward_with_proc("origin-chain", &root, 900)).unwrap();
        assert_eq!(body["claude_pid"], 903);
        assert_eq!(
            body["origin"],
            serde_json::json!({"kind": "orca", "id": "repo::/p/alpha", "target": "ab-1:2f"})
        );
        drop_tree(&root);
    }

    #[test]
    fn the_origin_leaves_out_a_variable_that_is_not_set() {
        let root = proc_tree(
            "origin-id-only",
            &[(900, "sh", 901, 11), (901, "claude", 1, 4444)],
        );
        crate::procinfo::fake::write_entry(&root, 901, "environ", b"ORCA_WORKTREE_ID=repo::/p\0");
        let body: serde_json::Value =
            serde_json::from_str(&forward_with_proc("origin-id-only", &root, 900)).unwrap();
        assert_eq!(
            body["origin"],
            serde_json::json!({"kind": "orca", "id": "repo::/p"})
        );
        assert!(body["origin"].get("target").is_none());
        drop_tree(&root);

        let root = proc_tree(
            "origin-target-only",
            &[(900, "sh", 901, 11), (901, "claude", 1, 4444)],
        );
        crate::procinfo::fake::write_entry(&root, 901, "environ", b"ORCA_PANE_KEY=1:2\0");
        let body: serde_json::Value =
            serde_json::from_str(&forward_with_proc("origin-target-only", &root, 900)).unwrap();
        assert_eq!(
            body["origin"],
            serde_json::json!({"kind": "orca", "target": "1:2"})
        );
        assert!(body["origin"].get("id").is_none());
        drop_tree(&root);

        for (tag, env) in [
            (
                "origin-agent-id-only",
                b"ORCA_AGENT_SESSION_ID=abc\0".as_slice(),
            ),
            (
                "origin-terminal-only",
                b"ORCA_TERMINAL_HANDLE=handle\0".as_slice(),
            ),
        ] {
            let root = proc_tree(tag, &[(900, "sh", 901, 11), (901, "claude", 1, 4444)]);
            crate::procinfo::fake::write_entry(&root, 901, "environ", env);
            let body: serde_json::Value =
                serde_json::from_str(&forward_with_proc(tag, &root, 900)).unwrap();
            assert_eq!(body["origin"], serde_json::json!({"kind": "orca"}), "{tag}");
            drop_tree(&root);
        }
    }

    #[test]
    fn a_chain_without_orca_markers_sends_no_origin() {
        let root = proc_tree(
            "origin-none",
            &[(900, "sh", 901, 11), (901, "claude", 1, 4444)],
        );
        crate::procinfo::fake::write_entry(
            &root,
            901,
            "environ",
            b"PATH=/usr/bin\0ORCA_SOMETHING=1\0",
        );
        let body: serde_json::Value =
            serde_json::from_str(&forward_with_proc("origin-none", &root, 900)).unwrap();
        assert_eq!(body["claude_pid"], 901);
        assert!(body.get("origin").is_none());
        drop_tree(&root);

        let root = proc_tree(
            "origin-no-claude",
            &[(910, "sh", 911, 21), (911, "bash", 1, 22)],
        );
        crate::procinfo::fake::write_entry(&root, 910, "environ", b"ORCA_WORKTREE_ID=repo::/p\0");
        let body: serde_json::Value =
            serde_json::from_str(&forward_with_proc("origin-no-claude", &root, 910)).unwrap();
        assert!(body.get("origin").is_none());
        assert!(body.get("claude_pid").map(|v| v.is_null()).unwrap_or(true));
        drop_tree(&root);
    }

    #[test]
    fn an_unreadable_environment_is_skipped() {
        let root = proc_tree(
            "origin-unreadable",
            &[
                (920, "sh", 921, 31),
                (921, "claude", 922, 32),
                (922, "bash", 1, 33),
            ],
        );
        std::fs::create_dir_all(root.path().join("921").join("environ")).unwrap();
        crate::procinfo::fake::write_entry(&root, 922, "environ", b"ORCA_WORKTREE_ID=repo::/p\0");
        let body: serde_json::Value =
            serde_json::from_str(&forward_with_proc("origin-unreadable", &root, 920)).unwrap();
        assert_eq!(body["claude_pid"], 921);
        assert_eq!(
            body["origin"],
            serde_json::json!({"kind": "orca", "id": "repo::/p"})
        );
        drop_tree(&root);

        let root = proc_tree(
            "origin-unreadable-alone",
            &[(930, "sh", 931, 41), (931, "claude", 1, 42)],
        );
        std::fs::create_dir_all(root.path().join("931").join("environ")).unwrap();
        let body: serde_json::Value =
            serde_json::from_str(&forward_with_proc("origin-unreadable-alone", &root, 930))
                .unwrap();
        assert_eq!(body["claude_pid"], 931);
        assert!(body.get("origin").is_none());
        drop_tree(&root);
    }
}
