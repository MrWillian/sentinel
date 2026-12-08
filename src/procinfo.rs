//! `/proc` facts about the `claude` process (AD-028).
//!
//! The hook walks its own ancestor chain to find the `claude` process and sends
//! its pid with the `starttime` from `/proc/<pid>/stat`; the daemon re-reads the
//! same file on arrival, and `focus` re-reads it on the click. The root is a
//! parameter so tests run against a fabricated tree instead of the live one.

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

    /// `comm == "claude"`: the positive criterion. `env`, `timeout` and `mise`
    /// are not shells either, so "the first process that is not a shell" would
    /// land on them.
    pub fn comm_is_claude(&self, pid: u32) -> bool {
        self.stat(pid).is_some_and(|stat| stat.comm == "claude")
    }

    /// The documented fallback for a `node` install, where `comm` is `node`:
    /// the basename of `/proc/<pid>/exe` or of `argv[0]` is `claude`.
    pub fn executable_is_claude(&self, pid: u32) -> bool {
        let dir = self.root.join(pid.to_string());
        if let Ok(target) = std::fs::read_link(dir.join("exe")) {
            if target.file_name().is_some_and(|name| name == "claude") {
                return true;
            }
        }
        let Ok(cmdline) = std::fs::read(dir.join("cmdline")) else {
            return false;
        };
        let argv0 = cmdline.split(|byte| *byte == 0).next().unwrap_or(&[]);
        Path::new(String::from_utf8_lossy(argv0).as_ref())
            .file_name()
            .is_some_and(|name| name == "claude")
    }

    /// The `claude` process of a chain: first by `comm`, then by the executable
    /// fallback, never deeper than [`MAX_DEPTH`].
    pub fn find_claude(&self, start: u32) -> Option<ProcId> {
        let chain = self.chain(start);
        chain
            .iter()
            .find(|pid| self.comm_is_claude(**pid))
            .or_else(|| chain.iter().find(|pid| self.executable_is_claude(**pid)))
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
        let Some(stat) = self.stat(id.pid) else {
            return false;
        };
        stat.starttime == id.starttime
            && (stat.comm == "claude" || self.executable_is_claude(id.pid))
    }

    /// The pid and start time to store for a session, or `None` when the pair
    /// the hook sent does not match what `/proc` says now.
    pub fn verified(&self, pid: Option<u32>, starttime: Option<u64>) -> Option<ProcId> {
        let id = ProcId {
            pid: pid?,
            starttime: starttime?,
        };
        self.is_live_claude(id).then_some(id)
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
    fn comm_is_the_positive_criterion_and_exe_is_the_fallback() {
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

        // A node install: comm is `node`, argv[0] points at `claude`.
        let root = proc_tree("fallback", &[(40, "node", 1, 400), (41, "sh", 40, 410)]);
        write_entry(&root, 41, "cmdline", b"claude\0--resume\0");
        assert!(!root.comm_is_claude(41));
        assert!(root.executable_is_claude(41));
        assert_eq!(
            root.find_claude(41),
            Some(ProcId {
                pid: 41,
                starttime: 410
            })
        );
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
}
