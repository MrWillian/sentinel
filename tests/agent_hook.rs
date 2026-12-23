//! `sentinel hook --agent` never blocks any agent when the daemon is down (P1 Núcleo AC 21).

mod common;

use common::*;
use sentinel::config::Paths;
use std::io::Write;
use std::net::TcpListener;
use std::process::{Command, Stdio};

const CURSOR_PROMPT: &str = r#"{
  "conversation_id": "82de43f6-e238-472b-87b1-b119402cd225",
  "session_id": "82de43f6-e238-472b-87b1-b119402cd225",
  "hook_event_name": "beforeSubmitPrompt",
  "cursor_version": "2026.12.10-bbb5732",
  "workspace_roots": ["/tmp/p"]
}"#;

fn hook_home(tag: &str, port: u16) -> Paths {
    let paths = temp_paths(tag);
    std::fs::create_dir_all(&paths.config_dir).unwrap();
    std::fs::write(
        paths.config_file(),
        serde_json::json!({ "port": port, "timeout_secs": 3 }).to_string(),
    )
    .unwrap();
    std::fs::write(paths.token_file(), TOKEN).unwrap();
    paths
}

fn closed_port() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.local_addr().unwrap().port()
}

#[test]
fn hook_exits_zero_and_silent_without_daemon_for_every_agent() {
    let port = closed_port();
    for (tag, args, stdin) in [
        (
            "claude-default",
            Vec::<&str>::new(),
            stop_event_json("s1", "/p/a", "fim"),
        ),
        (
            "claude-flag",
            vec!["--agent", "claude"],
            stop_event_json("s2", "/p/a", "fim"),
        ),
        (
            "cursor",
            vec!["--agent", "cursor"],
            CURSOR_PROMPT.to_string(),
        ),
    ] {
        let paths = hook_home(tag, port);
        let mut child = Command::new(env!("CARGO_BIN_EXE_sentinel"))
            .arg("hook")
            .args(&args)
            .env_clear()
            .env("PATH", std::env::var("PATH").unwrap_or_default())
            .env("HOME", &paths.home)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(stdin.as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        assert_eq!(out.status.code(), Some(0), "{tag}: {:?}", out.status);
        assert!(
            out.stdout.is_empty(),
            "{tag}: hook printed {:?}",
            String::from_utf8_lossy(&out.stdout)
        );
        let _ = std::fs::remove_dir_all(&paths.home);
    }
}
