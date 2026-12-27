//! JSON Lines log of events and decisions (RF-04); never holds file contents.

use crate::config::Paths;
use crate::protocol::{EventBody, PermissionBody};
use serde::Serialize;
use serde_json::Value;
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::PathBuf;
use time::format_description::well_known::Rfc3339;
use time::OffsetDateTime;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LogEntry {
    pub ts: String,
    pub session_id: String,
    pub event: String,
    pub tool: Option<String>,
    pub subject: Option<String>,
    pub decision: Option<String>,
    /// `notification`, `timeout`, `closed`, `disconnect` or `error`.
    pub source: Option<String>,
    pub latency_ms: Option<u64>,
}

impl LogEntry {
    /// Entry for a permission request. `subject` is the command (Bash) or the
    /// file path, never other input fields such as `content` or `new_string`.
    pub fn from_permission(
        body: &PermissionBody,
        decision: Option<&str>,
        source: Option<&str>,
        latency_ms: Option<u64>,
    ) -> LogEntry {
        LogEntry {
            ts: now(),
            session_id: body.session_id.clone(),
            event: body.hook_event.clone(),
            tool: Some(body.tool.clone()),
            subject: log_subject(&body.tool, &body.input),
            decision: decision.map(str::to_string),
            source: source.map(str::to_string),
            latency_ms,
        }
    }

    /// Entry for a `Stop`/`Notification` event: no tool, decision or latency.
    pub fn from_event(body: &EventBody) -> LogEntry {
        LogEntry {
            ts: now(),
            session_id: body.session_id.clone(),
            event: body.hook_event.clone(),
            tool: None,
            subject: None,
            decision: None,
            source: None,
            latency_ms: None,
        }
    }
}

fn log_subject(tool: &str, input: &Value) -> Option<String> {
    let keys: &[&str] = if tool == "Bash" {
        &["command"]
    } else {
        &["file_path", "notebook_path", "path"]
    };
    keys.iter()
        .find_map(|k| input.get(*k).and_then(Value::as_str))
        .map(str::to_string)
}

fn now() -> String {
    OffsetDateTime::now_utc()
        .format(&Rfc3339)
        .unwrap_or_default()
}

pub struct EventLog {
    path: PathBuf,
}

impl EventLog {
    pub fn new(paths: &Paths) -> EventLog {
        EventLog {
            path: paths.events_file(),
        }
    }

    /// Appends one line; any write failure is ignored (P2 Log AC 3).
    pub fn append(&self, entry: &LogEntry) {
        let _ = self.try_append(entry);
    }

    fn try_append(&self, entry: &LogEntry) -> std::io::Result<()> {
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir)?;
            std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
        }
        let mut line = serde_json::to_string(entry)?;
        line.push('\n');
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .mode(0o600)
            .open(&self.path)?;
        // The file may already exist with a wider mode, or predate this rule.
        file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
        file.write_all(line.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn temp_paths(tag: &str) -> Paths {
        let root =
            std::env::temp_dir().join(format!("sentinel-eventlog-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        Paths::from_vars(Some(root.to_str().unwrap()), None, None)
    }

    fn body(tool: &str, input: Value) -> PermissionBody {
        PermissionBody {
            session_id: "abc123".into(),
            cwd: "/home/user/demo".into(),
            hook_event: "PermissionRequest".into(),
            tool: tool.into(),
            input,
            transcript_path: None,
            permission_suggestions: vec![],
            claude_pid: None,
            claude_starttime: None,
            agent: None,
            agent_pid: None,
            agent_starttime: None,
            origin: None,
        }
    }

    fn lines(paths: &Paths) -> Vec<Value> {
        std::fs::read_to_string(paths.events_file())
            .unwrap()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }

    #[test]
    fn write_tool_logs_path_never_content() {
        let paths = temp_paths("write");
        let log = EventLog::new(&paths);
        let write = body(
            "Write",
            json!({ "file_path": "/home/user/demo/secret.txt", "content": "TOP-SECRET-CONTENT" }),
        );
        let edit = body(
            "Edit",
            json!({
                "file_path": "/home/user/demo/main.rs",
                "old_string": "OLD-SECRET",
                "new_string": "NEW-SECRET"
            }),
        );
        log.append(&LogEntry::from_permission(
            &write,
            Some("allow"),
            Some("notification"),
            Some(1200),
        ));
        log.append(&LogEntry::from_permission(
            &edit,
            None,
            Some("timeout"),
            Some(120000),
        ));

        let raw = std::fs::read_to_string(paths.events_file()).unwrap();
        for secret in ["TOP-SECRET-CONTENT", "OLD-SECRET", "NEW-SECRET"] {
            assert!(!raw.contains(secret), "log leaked {secret}");
        }
        for key in ["\"content\"", "\"old_string\"", "\"new_string\""] {
            assert!(!raw.contains(key), "log has {key}");
        }

        let l = lines(&paths);
        assert_eq!(l.len(), 2);
        assert_eq!(l[0]["subject"], "/home/user/demo/secret.txt");
        assert_eq!(l[0]["session_id"], "abc123");
        assert_eq!(l[0]["event"], "PermissionRequest");
        assert_eq!(l[0]["tool"], "Write");
        assert_eq!(l[0]["decision"], "allow");
        assert_eq!(l[0]["source"], "notification");
        assert_eq!(l[0]["latency_ms"], 1200);
        let ts = l[0]["ts"].as_str().unwrap();
        // RFC 3339 in UTC, e.g. 2026-11-17T12:34:56.789Z.
        let b = ts.as_bytes();
        assert!(
            b.len() >= 20
                && (b[4], b[7], b[10], b[13], b[16]) == (b'-', b'-', b'T', b':', b':')
                && ts.ends_with('Z'),
            "ts {ts}"
        );

        assert_eq!(l[1]["subject"], "/home/user/demo/main.rs");
        assert_eq!(l[1]["tool"], "Edit");
        assert!(l[1]["decision"].is_null());
        assert_eq!(l[1]["source"], "timeout");
        let _ = std::fs::remove_dir_all(&paths.home);
    }

    #[test]
    fn bash_logs_command_and_unknown_input_logs_no_subject() {
        let bash = LogEntry::from_permission(
            &body("Bash", json!({ "command": "npm test", "description": "d" })),
            Some("deny"),
            Some("notification"),
            Some(5),
        );
        assert_eq!(bash.subject.as_deref(), Some("npm test"));
        let other = LogEntry::from_permission(
            &body("Task", json!({ "prompt": "do something" })),
            None,
            Some("error"),
            None,
        );
        assert_eq!(other.subject, None);
    }

    #[test]
    fn event_entry_has_session_and_event_without_message() {
        let e = LogEntry::from_event(&EventBody {
            session_id: "abc123".into(),
            cwd: "/home/user/demo".into(),
            hook_event: "Stop".into(),
            message: None,
            notification_type: None,
            last_assistant_message: Some("SECRET-REPLY".into()),
            transcript_path: None,
            claude_pid: None,
            claude_starttime: None,
            agent: None,
            agent_pid: None,
            agent_starttime: None,
            origin: None,
            generation_id: None,
        });
        assert!(!serde_json::to_string(&e).unwrap().contains("SECRET-REPLY"));
        assert_eq!(e.session_id, "abc123");
        assert_eq!(e.event, "Stop");
        assert_eq!(
            (e.tool, e.subject, e.decision, e.source, e.latency_ms),
            (None, None, None, None, None)
        );
    }

    #[test]
    fn append_ignores_unwritable_path() {
        let paths = temp_paths("unwritable");
        // The state dir's parent is a regular file, so nothing can be created there.
        std::fs::create_dir_all(&paths.home).unwrap();
        let blocker = paths.state_dir.parent().unwrap();
        std::fs::create_dir_all(blocker.parent().unwrap()).unwrap();
        std::fs::write(blocker, "not a dir").unwrap();

        let log = EventLog::new(&paths);
        let entry = LogEntry::from_permission(
            &body("Bash", json!({ "command": "ls" })),
            Some("allow"),
            Some("notification"),
            Some(1),
        );
        log.append(&entry);
        log.append(&entry);
        assert!(!paths.events_file().exists());
        let _ = std::fs::remove_dir_all(&paths.home);
    }

    #[test]
    fn state_dir_is_0700_and_events_file_is_0600_for_new_and_existing() {
        use std::os::unix::fs::PermissionsExt;

        let paths = temp_paths("perms");
        let log = EventLog::new(&paths);
        let entry = LogEntry::from_permission(
            &body("Bash", json!({ "command": "ls" })),
            Some("allow"),
            Some("notification"),
            Some(1),
        );
        log.append(&entry);
        assert_eq!(
            std::fs::metadata(&paths.state_dir)
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o700
        );
        assert_eq!(
            std::fs::metadata(paths.events_file())
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o600
        );

        // Wider modes on the directory and file already there are tightened too.
        std::fs::set_permissions(&paths.state_dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::fs::set_permissions(paths.events_file(), std::fs::Permissions::from_mode(0o644))
            .unwrap();
        log.append(&entry);
        assert_eq!(
            std::fs::metadata(&paths.state_dir)
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o700
        );
        assert_eq!(
            std::fs::metadata(paths.events_file())
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o600
        );
        let _ = std::fs::remove_dir_all(&paths.home);
    }
}
