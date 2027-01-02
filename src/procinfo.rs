//! `/proc` facts about the `claude` process (AD-028).
//!
//! The hook walks its own ancestor chain to find the `claude` process and sends
//! its pid with the `starttime` from `/proc/<pid>/stat`; the daemon re-reads the
//! same file on arrival, and `focus` re-reads it on the click. The root is a
//! parameter so tests run against a fabricated tree instead of the live one.

use crate::agent::Agent;
use std::path::{Path, PathBuf};

/// How many ancestors the hook follows before giving up.
pub const MAX_DEPTH: usize = 16;

/// A process as the moment it was seen: the pid alone is reused, `starttime`
/// is not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProcId {
    pub pid: u32,
    pub starttime: u64,
}

/// The fields of `/proc/<pid>/stat` this crate needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stat {
    /// Field 2, without the parens.
    pub comm: String,
    /// Field 4.
    pub ppid: u32,
    /// Field 22.
    pub starttime: u64,
}

/// A `/proc`-shaped directory.
#[derive(Debug, Clone)]
pub struct ProcRoot {
    root: PathBuf,
}

impl Default for ProcRoot {
    fn default() -> Self {
        ProcRoot::system()
    }
}

impl ProcRoot {
    pub fn system() -> ProcRoot {
        ProcRoot::at("/proc")
    }

    pub fn at(root: impl Into<PathBuf>) -> ProcRoot {
        ProcRoot { root: root.into() }
    }

    pub fn path(&self) -> &Path {
        &self.root
    }

    pub fn stat(&self, pid: u32) -> Option<Stat> {
        let text = std::fs::read_to_string(self.root.join(pid.to_string()).join("stat")).ok()?;
        parse_stat(&text)
    }

    /// The pid as it is now, start time included.
    pub fn id(&self, pid: u32) -> Option<ProcId> {
        self.stat(pid).map(|stat| ProcId {
            pid,
            starttime: stat.starttime,
        })
    }

    /// `true` when the process is one of the agent's: one of its `comm` names,
    /// or, for an agent whose `comm` cannot identify it, an argument of its
    /// command line with the agent's marker (AD-065). Never reads `environ` or
    /// `exe`.
    fn matches_agent(&self, pid: u32, agent: Agent) -> bool {
        if !agent.comms().is_empty() {
            return self
                .stat(pid)
                .is_some_and(|stat| agent.comms().contains(&stat.comm.as_str()));
        }
        let Some((prefix, suffix)) = agent.cmdline_marker() else {
            return false;
        };
        let Some(cmdline) = self.cmdline(pid) else {
            return false;
        };
        let arguments: Vec<&[u8]> = cmdline
            .split(|byte| *byte == 0)
            .filter(|argument| !argument.is_empty())
            .collect();
        for (i, argument) in arguments.iter().enumerate() {
            let Ok(argument) = std::str::from_utf8(argument) else {
                continue;
            };
            let Some(at) = argument.find(prefix) else {
                continue;
            };
            let tail = &argument[at + prefix.len()..];
            if tail.len() <= suffix.len() || !tail.ends_with(suffix) {
                continue;
            }
            // `index.js worker-server` is the second process of the install,
            // not the agent's session process (spike.md, AD-065).
            let worker_server = arguments[i + 1..]
                .iter()
                .any(|argument| *argument == b"worker-server");
            if !worker_server {
                return true;
            }
        }
        false
    }

    fn cmdline(&self, pid: u32) -> Option<Vec<u8>> {
        std::fs::read(self.root.join(pid.to_string()).join("cmdline")).ok()
    }

    /// `comm == "claude"`: the positive criterion. `env`, `timeout` and `mise`
    /// are not shells either, so "the first process that is not a shell" would
    /// land on them.
    pub fn comm_is_claude(&self, pid: u32) -> bool {
        self.matches_agent(pid, Agent::Claude)
    }

    /// The `claude` process of a chain: the first with `comm == "claude"`,
    /// never deeper than [`MAX_DEPTH`].
    ///
    /// AD-028 keeps the `comm` criterion only. The `node`-install fallback
    /// (basename of `/proc/<pid>/exe` or `argv[0]`) is documented there as
    /// entering the code only with an amendment to that AD, so it is not here.
    pub fn find_claude(&self, start: u32) -> Option<ProcId> {
        self.find_agent(start, Agent::Claude)
    }

    /// The agent's process of a chain: the first matching process, never deeper
    /// than [`MAX_DEPTH`].
    pub fn find_agent(&self, start: u32, agent: Agent) -> Option<ProcId> {
        let chain = self.chain(start);
        chain
            .iter()
            .find(|pid| self.matches_agent(**pid, agent))
            .and_then(|pid| self.id(*pid))
    }

    /// `start` and up to [`MAX_DEPTH`] ancestors, nearest first.
    pub fn chain(&self, start: u32) -> Vec<u32> {
        let mut chain = Vec::new();
        let mut current = Some(start);
        while let Some(pid) = current {
            if chain.len() == MAX_DEPTH || pid <= 1 || chain.contains(&pid) {
                break;
            }
            chain.push(pid);
            let Some(stat) = self.stat(pid) else {
                break;
            };
            current = (stat.ppid > 1 && stat.ppid != pid).then_some(stat.ppid);
        }
        chain
    }

    /// `true` only when the pid still exists, still is `claude` and its
    /// `starttime` is the one given: a reused pid is not this session.
    pub fn is_live_claude(&self, id: ProcId) -> bool {
        self.is_live_agent(id, Agent::Claude)
    }

    /// `true` only when the pid still exists, still is the agent's process and
    /// its `starttime` is the one given: a reused pid is not this session.
    pub fn is_live_agent(&self, id: ProcId, agent: Agent) -> bool {
        let Some(stat) = self.stat(id.pid) else {
            return false;
        };
        stat.starttime == id.starttime && self.matches_agent(id.pid, agent)
    }

    /// The pid and start time to store for a session, or `None` when the pair
    /// the hook sent does not match what `/proc` says now.
    pub fn verified(&self, pid: Option<u32>, starttime: Option<u64>) -> Option<ProcId> {
        self.verified_agent(pid, starttime, Agent::Claude)
    }

    /// Same as `verified`, for the session's agent.
    pub fn verified_agent(
        &self,
        pid: Option<u32>,
        starttime: Option<u64>,
        agent: Agent,
    ) -> Option<ProcId> {
        let id = ProcId {
            pid: pid?,
            starttime: starttime?,
        };
        self.is_live_agent(id, agent).then_some(id)
    }
}

/// `comm`, `ppid` and `starttime` from `/proc/<pid>/stat`. The command name may
/// hold spaces and parens, so the fields resume after the last `)`.
pub fn parse_stat(text: &str) -> Option<Stat> {
    let open = text.find('(')?;
    let close = text.rfind(')')?;
    let rest = text.get(close + 1..)?;
    let mut fields = rest.split_whitespace();
    let _state = fields.next()?;
    let ppid = fields.next()?.parse().ok()?;
    // Field 22 overall; the iterator is at field 3 here.
    let starttime = fields.nth(17)?.parse().ok()?;
    Some(Stat {
        comm: text.get(open + 1..close)?.to_string(),
        ppid,
        starttime,
    })
}

/// Parent pid from `/proc/<pid>/stat`.
pub fn parent_pid(root: &ProcRoot, pid: u32) -> Option<u32> {
    root.stat(pid).map(|stat| stat.ppid)
}

#[cfg(test)]
pub(crate) mod fake {
    use super::ProcRoot;
    use std::path::Path;

    /// A `/proc` tree with `entries` as `(pid, comm, ppid, starttime)`.
    pub fn proc_tree(tag: &str, entries: &[(u32, &str, u32, u64)]) -> ProcRoot {
        let dir = std::env::temp_dir().join(format!("sentinel-proc-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for (pid, comm, ppid, starttime) in entries {
            let entry = dir.join(pid.to_string());
            std::fs::create_dir_all(&entry).unwrap();
            std::fs::write(entry.join("stat"), stat_line(*pid, comm, *ppid, *starttime)).unwrap();
        }
        ProcRoot::at(dir)
    }

    /// A stat line with every field before `starttime` present but zero.
    pub fn stat_line(pid: u32, comm: &str, ppid: u32, starttime: u64) -> String {
        let mut fields = vec!["S".to_string(), ppid.to_string()];
        for _ in 0..17 {
            fields.push("0".to_string());
        }
        fields.push(starttime.to_string());
        format!("{pid} ({comm}) {}\n", fields.join(" "))
    }

    /// Removes the tree when the test is done.
    pub fn drop_tree(root: &ProcRoot) {
        let _ = std::fs::remove_dir_all(root.path());
    }

    /// Writes a file into a pid's entry, e.g. `cmdline`.
    pub fn write_entry(root: &ProcRoot, pid: u32, name: &str, bytes: &[u8]) {
        write_at(&root.path().join(pid.to_string()), name, bytes);
    }

    fn write_at(dir: &Path, name: &str, bytes: &[u8]) {
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(dir.join(name), bytes).unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::fake::{drop_tree, proc_tree, stat_line, write_entry};
    use super::*;

    #[test]
    fn stat_parses_the_fields_after_the_last_paren() {
        let line =
            "4321 (a b) c) S 4000 4321 4321 0 -1 4194560 100 0 0 0 1 2 0 0 20 0 3 0 98765 0 0";
        let stat = parse_stat(line).unwrap();
        assert_eq!(stat.comm, "a b) c");
        assert_eq!(stat.ppid, 4000);
        assert_eq!(stat.starttime, 98765);
        assert_eq!(parse_stat("not a stat line"), None);
    }

    #[test]
    fn the_chain_stops_at_init_and_at_sixteen_levels() {
        // pid 10 -> 9 -> ... -> 1; every parent readable.
        let entries: Vec<(u32, &str, u32, u64)> = (2..=10)
            .map(|pid| (pid, "sh", pid - 1, 100 + u64::from(pid)))
            .collect();
        let root = proc_tree("chain-init", &entries);
        assert_eq!(root.chain(10), vec![10, 9, 8, 7, 6, 5, 4, 3, 2]);
        drop_tree(&root);

        // 200 pids deep: the walk stops at MAX_DEPTH entries.
        let deep: Vec<(u32, &str, u32, u64)> = (1..=200)
            .map(|pid| (pid + 1000, "sh", pid + 999, u64::from(pid)))
            .collect();
        let root = proc_tree("chain-deep", &deep);
        let chain = root.chain(1200);
        assert_eq!(chain.len(), MAX_DEPTH);
        assert_eq!(chain[0], 1200);
        drop_tree(&root);
    }

    #[test]
    fn comm_is_the_positive_criterion() {
        let root = proc_tree(
            "criterion",
            &[
                (30, "env", 20, 300),
                (20, "claude", 10, 200),
                (10, "bash", 1, 100),
            ],
        );
        // `env` and `bash` are not shells we want; `claude` is found past them.
        assert!(!root.comm_is_claude(30));
        assert_eq!(
            root.find_claude(30),
            Some(ProcId {
                pid: 20,
                starttime: 200
            })
        );
        drop_tree(&root);

        // A `node` install has no `comm == "claude"`, and AD-028 keeps the
        // executable fallback out of the code until that AD is amended.
        let root = proc_tree("nofallback", &[(40, "node", 1, 400), (41, "sh", 40, 410)]);
        write_entry(&root, 41, "cmdline", b"claude\0--resume\0");
        assert!(!root.comm_is_claude(41));
        assert_eq!(root.find_claude(41), None);
        drop_tree(&root);
    }

    #[test]
    fn a_chain_without_claude_finds_nothing() {
        let root = proc_tree(
            "noclau",
            &[
                (52, "mise", 51, 520),
                (51, "bash", 50, 510),
                (50, "timeout", 1, 500),
            ],
        );
        assert_eq!(root.find_claude(52), None);
        drop_tree(&root);
    }

    #[test]
    fn a_reused_pid_is_not_live() {
        let root = proc_tree("reuse", &[(60, "claude", 1, 600)]);
        let id = ProcId {
            pid: 60,
            starttime: 600,
        };
        assert!(root.is_live_claude(id));
        // Same pid, another start time: another process.
        assert!(!root.is_live_claude(ProcId {
            pid: 60,
            starttime: 601
        }));
        // Same pid and start time, but another executable.
        std::fs::write(root.path().join("60/stat"), stat_line(60, "bash", 1, 600)).unwrap();
        assert!(!root.is_live_claude(id));
        // Gone.
        std::fs::remove_dir_all(root.path().join("60")).unwrap();
        assert!(!root.is_live_claude(id));
        drop_tree(&root);
    }

    #[test]
    fn verified_needs_both_fields_and_a_match() {
        let root = proc_tree("verified", &[(70, "claude", 1, 700)]);
        assert_eq!(
            root.verified(Some(70), Some(700)),
            Some(ProcId {
                pid: 70,
                starttime: 700
            })
        );
        assert_eq!(root.verified(Some(70), None), None);
        assert_eq!(root.verified(None, Some(700)), None);
        assert_eq!(root.verified(Some(70), Some(701)), None);
        assert_eq!(root.verified(Some(71), Some(700)), None);
        drop_tree(&root);
    }

    #[test]
    fn session_of_a_dead_or_reused_pid_expires_for_every_agent() {
        for agent in Agent::ALL {
            let tag = format!("expire-{}", agent.wire());
            let root = match agent {
                // No process marker yet: its session never holds a pid.
                Agent::Grok => continue,
                Agent::Claude => proc_tree(&tag, &[(80, "claude", 1, 800)]),
                Agent::Opencode => proc_tree(&tag, &[(80, "opencode2", 1, 800)]),
                Agent::Cursor => {
                    let root = proc_tree(&tag, &[(80, "MainThread", 1, 800)]);
                    write_entry(
                        &root,
                        80,
                        "cmdline",
                        b"/usr/bin/node\0/opt/cursor-agent/versions/1.0.0/index.js\0",
                    );
                    root
                }
            };
            let id = ProcId {
                pid: 80,
                starttime: 800,
            };
            assert!(root.is_live_agent(id, agent), "{agent:?}");
            assert_eq!(root.verified_agent(Some(80), Some(800), agent), Some(id));
            // Another start time: a reused pid.
            assert!(!root.is_live_agent(
                ProcId {
                    pid: 80,
                    starttime: 801
                },
                agent
            ));
            // Same pid and start time, but now another program answers.
            match agent {
                Agent::Cursor => {
                    write_entry(&root, 80, "cmdline", b"/usr/bin/node\0app.js\0");
                }
                _ => {
                    std::fs::write(root.path().join("80/stat"), stat_line(80, "sh", 1, 800))
                        .unwrap();
                }
            }
            assert!(!root.is_live_agent(id, agent));
            // Gone from /proc.
            std::fs::remove_dir_all(root.path().join("80")).unwrap();
            assert!(!root.is_live_agent(id, agent));
            // The daemon drops its session at the usual deadline, not before.
            let ttl = std::time::Duration::from_secs(3600);
            let mut state = crate::daemon::state::State::new(ttl);
            let start = std::time::Instant::now();
            state.touch_session_with_agent(
                agent,
                "s1",
                "/p/a",
                "Stop",
                Some(id.pid),
                Some(id.starttime),
                start,
                None,
            );
            state.expire(start + ttl - std::time::Duration::from_secs(1));
            assert_eq!(state.snapshot().sessions.len(), 1, "{agent:?}");
            state.expire(start + ttl);
            assert!(state.snapshot().sessions.is_empty(), "{agent:?}");
            drop_tree(&root);
        }
    }

    #[test]
    fn finds_the_opencode_process_by_any_of_its_comm_names() {
        for comm in Agent::Opencode.comms() {
            let tag = format!("opencode-{}", comm.replace('.', "_"));
            let root = proc_tree(
                &tag,
                &[
                    (32, "bash", 30, 320),
                    (31, "env", 30, 310),
                    (30, comm, 1, 300),
                ],
            );
            assert!(!root.comm_is_claude(30));
            let found = root.find_agent(32, Agent::Opencode);
            assert_eq!(
                found,
                Some(ProcId {
                    pid: 30,
                    starttime: 300
                }),
                "{comm}"
            );
            assert!(root.is_live_agent(found.unwrap(), Agent::Opencode));
            assert_eq!(root.find_claude(32), None);
            drop_tree(&root);
        }
    }

    #[test]
    fn finds_the_cursor_agent_process() {
        let root = proc_tree(
            "cursor",
            &[
                (42, "bash", 41, 420),
                (41, "MainThread", 40, 410),
                (40, "MainThread", 1, 400),
            ],
        );
        write_entry(&root, 42, "cmdline", b"/bin/bash\0--login\0");
        write_entry(
            &root,
            41,
            "cmdline",
            b"/bin/bash\0/home/u/.local/share/cursor-agent/versions/2026.12.1/index.js\0",
        );
        write_entry(
            &root,
            40,
            "cmdline",
            b"/usr/bin/node\0/home/u/.local/share/cursor-agent/versions/2026.12.1/index.js\0--flag\0",
        );
        let expected = ProcId {
            pid: 41,
            starttime: 410,
        };
        assert_eq!(root.find_agent(42, Agent::Cursor), Some(expected));
        assert!(root.is_live_agent(expected, Agent::Cursor));
        assert_eq!(
            root.verified_agent(Some(41), Some(410), Agent::Cursor),
            Some(expected)
        );
        // The same process is not Claude nor opencode.
        assert_eq!(root.find_agent(42, Agent::Claude), None);
        assert_eq!(root.find_agent(42, Agent::Opencode), None);
        drop_tree(&root);
    }

    #[test]
    fn another_program_is_not_taken_for_the_cursor_agent() {
        let root = proc_tree(
            "cursor-other",
            &[(50, "MainThread", 1, 500), (51, "MainThread", 1, 510)],
        );
        write_entry(&root, 50, "cmdline", b"/usr/bin/node\0app.js\0");
        write_entry(
            &root,
            51,
            "cmdline",
            b"/usr/bin/node\0/home/u/.local/share/cursor-agent/versions/1.0.0/other.js\0",
        );
        assert_eq!(root.find_agent(50, Agent::Cursor), None);
        assert_eq!(root.find_agent(51, Agent::Cursor), None);
        assert!(!root.is_live_agent(
            ProcId {
                pid: 50,
                starttime: 500
            },
            Agent::Cursor
        ));
        drop_tree(&root);
    }

    #[test]
    fn cursor_worker_server_is_not_the_cursor_agent() {
        let root = proc_tree(
            "cursor-worker",
            &[(60, "MainThread", 1, 600), (61, "MainThread", 1, 610)],
        );
        write_entry(
            &root,
            60,
            "cmdline",
            b"/usr/bin/node\0/home/u/.local/share/cursor-agent/versions/1.0.0/index.js\0",
        );
        // This used to match too: the index.js argument alone was enough. The
        // worker-server must not keep a session alive with the wrong process.
        write_entry(
            &root,
            61,
            "cmdline",
            b"/usr/bin/node\0/home/u/.local/share/cursor-agent/versions/1.0.0/index.js\0worker-server\0",
        );
        assert_eq!(
            root.find_agent(60, Agent::Cursor),
            Some(ProcId {
                pid: 60,
                starttime: 600
            })
        );
        assert_eq!(root.find_agent(61, Agent::Cursor), None);
        assert!(!root.is_live_agent(
            ProcId {
                pid: 61,
                starttime: 610
            },
            Agent::Cursor
        ));
        drop_tree(&root);
    }
}
