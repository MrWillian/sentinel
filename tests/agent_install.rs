//! Per-agent install choice, flags, summary and untouched undetected agents (P1 Instalação).

mod common;

use common::temp_paths;
use sentinel::agent::Agent;
use sentinel::config::{Config, Paths};
use sentinel::installer::agents::{self, Choice};
use sentinel::installer::{self, Stop, System};
use serde_json::{json, Value};
use std::ffi::OsString;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

struct FakeSystem {
    path: Option<OsString>,
}

impl System for FakeSystem {
    fn claude_version(&self) -> Option<String> {
        Some("2.1.326 (Claude Code)".into())
    }
    fn systemctl(&self, _args: &[&str]) -> Result<(), String> {
        Ok(())
    }
    fn daemon_active(&self) -> bool {
        false
    }
    fn daemon_enabled(&self) -> bool {
        false
    }
    fn update_icon_cache(&self, _theme_dir: &Path) -> Result<(), String> {
        Ok(())
    }
    fn path_var(&self) -> Option<OsString> {
        self.path.clone()
    }
    fn widget_load_errors(&self, _path: &Path) -> Vec<String> {
        Vec::new()
    }
    fn has_display(&self) -> bool {
        false
    }
    fn widget_running(&self) -> bool {
        false
    }
    fn stop_widget(&self, _path: &Path, _which: Stop) -> Result<(), String> {
        Ok(())
    }
    fn start_widget(&self, _path: &Path) -> Result<(), String> {
        Ok(())
    }
}

fn empty_bin(paths: &Paths) -> PathBuf {
    let dir = paths.home.join("empty-bin");
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn source_bin(paths: &Paths) -> PathBuf {
    let src = paths.home.join("build/sentinel");
    if !src.exists() {
        std::fs::create_dir_all(src.parent().unwrap()).unwrap();
        std::fs::write(&src, b"sentinel-src-bin").unwrap();
    }
    src
}

fn install(paths: &Paths, choice: &Choice) -> installer::Report {
    let sys = FakeSystem {
        path: Some(empty_bin(paths).into_os_string()),
    };
    installer::install_with_choice(paths, &Config::default(), &source_bin(paths), &sys, choice)
        .unwrap()
}

fn read_json(path: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn record(paths: &Paths) -> Value {
    read_json(&paths.state_dir.join("install.json"))
}

fn cursor_file(paths: &Paths) -> PathBuf {
    paths.home.join(".cursor/hooks.json")
}

fn opencode_file(paths: &Paths) -> PathBuf {
    paths.home.join(".config/opencode/plugins/sentinel.js")
}

fn wait_with_open_stdin(mut child: Child, limit: Duration) -> (i32, String, String) {
    let _open_stdin = child.stdin.take();
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if started.elapsed() > limit {
            let _ = child.kill();
            let _ = child.wait();
            panic!("sentinel install waited for stdin for more than {limit:?}");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let mut stdout = String::new();
    let mut stderr = String::new();
    child
        .stdout
        .take()
        .unwrap()
        .read_to_string(&mut stdout)
        .unwrap();
    child
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut stderr)
        .unwrap();
    (status.code().unwrap_or(1), stdout, stderr)
}

fn cli_install(paths: &Paths, args: &[&str]) -> (i32, String, String) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_sentinel"))
        .arg("install")
        .args(args)
        .env_clear()
        .env("HOME", &paths.home)
        .env("PATH", empty_bin(paths))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    if args.is_empty() {
        wait_with_open_stdin(child, Duration::from_secs(10))
    } else {
        let _ = child.stdin.take();
        let out = child.wait_with_output().unwrap();
        (
            out.status.code().unwrap_or(1),
            String::from_utf8_lossy(&out.stdout).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    }
}

#[test]
fn install_without_flags_integrates_detected_agents_and_never_reads_stdin() {
    let paths = temp_paths("agent-default");
    std::fs::create_dir_all(paths.home.join(".cursor")).unwrap();
    std::fs::create_dir_all(paths.home.join(".config/opencode")).unwrap();
    // Keep stdin open: an install that reads it would hang here.
    let (code, stdout, stderr) = cli_install(&paths, &[]);
    assert_eq!(code, 0, "stdout: {stdout}\nstderr: {stderr}");
    let rec = record(&paths);
    for agent in ["claude", "cursor", "opencode"] {
        assert!(
            rec["agents"]["integrated"].get(agent).is_some(),
            "{agent}: {rec}"
        );
    }
    let hooks = read_json(&cursor_file(&paths));
    assert_eq!(
        hooks["hooks"]["beforeSubmitPrompt"][0]["command"],
        format!("\"{}\" hook --agent cursor", paths.bin_file().display())
    );
    assert!(opencode_file(&paths).is_file());
    assert!(!std::fs::read_to_string(opencode_file(&paths))
        .unwrap()
        .is_empty());
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn agent_flag_integrates_an_undetected_agent_and_records_it() {
    for agent in [Agent::Cursor, Agent::Opencode] {
        let paths = temp_paths(&format!("agent-flag-{}", agent.wire()));
        let choice = Choice {
            include: vec![agent],
            skip: Vec::new(),
        };
        assert!(agents::detect(
            &paths,
            Some(empty_bin(&paths).as_os_str().to_owned().as_ref())
        )
        .is_empty());
        let report = install(&paths, &choice);
        let rec = record(&paths);
        assert_eq!(rec["agents"]["include"], json!([agent.wire()]));
        assert!(
            rec["agents"]["integrated"].get(agent.wire()).is_some(),
            "{rec}"
        );
        match agent {
            Agent::Cursor => {
                assert!(cursor_file(&paths).is_file());
                assert!(!opencode_file(&paths).exists());
            }
            Agent::Opencode => {
                assert!(opencode_file(&paths).is_file());
                assert!(!cursor_file(&paths).exists());
            }
            Agent::Claude => unreachable!(),
        }
        let summary = report.summary.join("\n");
        assert!(summary.contains(agent.label()), "{summary}");
        assert!(summary.contains("uninstall"), "{summary}");
        let _ = std::fs::remove_dir_all(&paths.home);
    }
}

#[test]
fn skip_agent_removes_ours_and_records_the_skip() {
    let paths = temp_paths("agent-skip");
    std::fs::create_dir_all(paths.home.join(".cursor")).unwrap();
    std::fs::create_dir_all(paths.home.join(".config/opencode")).unwrap();
    let third_party = json!({
        "version": 1,
        "hooks": {
            "beforeSubmitPrompt": [{ "command": "/opt/orca/hook.sh" }],
            "stop": [{ "command": "rtk hook stop" }],
            "preToolUse": [{ "command": "rtk hook preToolUse" }]
        }
    });
    std::fs::write(
        cursor_file(&paths),
        serde_json::to_string_pretty(&third_party).unwrap(),
    )
    .unwrap();
    install(&paths, &Choice::default());
    assert!(read_json(&cursor_file(&paths))["hooks"]["stop"]
        .as_array()
        .unwrap()
        .iter()
        .any(|entry| entry["command"]
            .as_str()
            .is_some_and(|c| c.contains("--agent cursor"))));
    let plugin_before = std::fs::read(opencode_file(&paths)).unwrap();

    let skip = Choice {
        include: Vec::new(),
        skip: vec![Agent::Cursor],
    };
    let report = install(&paths, &skip);
    assert_eq!(read_json(&cursor_file(&paths)), third_party);
    assert_eq!(std::fs::read(opencode_file(&paths)).unwrap(), plugin_before);
    let rec = record(&paths);
    assert_eq!(rec["agents"]["skip"], json!(["cursor"]));
    assert!(rec["agents"]["integrated"].get("cursor").is_none());
    assert!(rec["agents"]["integrated"].get("opencode").is_some());
    assert!(rec["agents"]["integrated"].get("claude").is_some(), "{rec}");
    let summary = report.summary.join("\n");
    assert!(!summary.contains("Cursor"), "{summary}");
    assert!(summary.contains("opencode"), "{summary}");
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn skip_agent_claude_is_a_usage_error() {
    let paths = temp_paths("agent-skip-claude");
    std::fs::create_dir_all(paths.home.join(".claude")).unwrap();
    let settings = paths.home.join(".claude/settings.json");
    let original = br#"{"model":"opus"}"#;
    std::fs::write(&settings, original).unwrap();
    let (code, _stdout, stderr) = cli_install(&paths, &["--skip-agent", "claude"]);
    assert_ne!(code, 0);
    assert_eq!(code, 2, "{stderr}");
    assert!(stderr.contains("claude"), "{stderr}");
    assert_eq!(std::fs::read(&settings).unwrap(), original);
    assert!(!paths.state_dir.join("install.json").exists());
    assert!(!paths.bin_file().exists());
    assert!(!cursor_file(&paths).exists());
    assert!(!opencode_file(&paths).exists());

    // The direct installer entry point refuses the same choice without touching anything.
    let choice = Choice {
        include: Vec::new(),
        skip: vec![Agent::Claude],
    };
    let sys = FakeSystem {
        path: Some(empty_bin(&paths).into_os_string()),
    };
    assert!(installer::install_with_choice(
        &paths,
        &Config::default(),
        &source_bin(&paths),
        &sys,
        &choice
    )
    .is_err());
    assert_eq!(std::fs::read(&settings).unwrap(), original);
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn summary_lists_each_integrated_agent_and_omits_the_others() {
    let paths = temp_paths("agent-summary");
    std::fs::create_dir_all(paths.home.join(".cursor")).unwrap();
    let (code, stdout, stderr) = cli_install(&paths, &["--skip-agent", "cursor"]);
    assert_eq!(code, 0, "stderr: {stderr}");
    let claude_line = format!(
        "Claude: hooks em {}; o uninstall remove os hooks do Sentinel",
        paths.home.join(".claude/settings.json").display()
    );
    assert!(stdout.contains(&claude_line), "{stdout}");
    assert!(!stdout.contains("Cursor"), "{stdout}");
    assert!(!stdout.contains("cursor"), "{stdout}");
    assert!(!stdout.contains("opencode"), "{stdout}");
    assert!(!cursor_file(&paths).exists());
    assert!(!opencode_file(&paths).exists());
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn undetected_agent_is_not_touched() {
    let paths = temp_paths("agent-untouched");
    install(&paths, &Choice::default());
    assert!(!paths.home.join(".cursor").exists());
    assert!(!paths.home.join(".config/opencode").exists());
    assert!(!cursor_file(&paths).exists());
    assert!(!opencode_file(&paths).exists());
    let rec = record(&paths);
    assert!(rec["agents"]["integrated"].get("claude").is_some());
    assert!(rec["agents"]["integrated"].get("cursor").is_none());
    assert!(rec["agents"]["integrated"].get("opencode").is_none());
    let _ = std::fs::remove_dir_all(&paths.home);
}
