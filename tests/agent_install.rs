//! Per-agent install choice, flags, summary and untouched undetected agents (P1 Instalação).

mod common;

use common::temp_paths;
use sentinel::agent::Agent;
use sentinel::config::{Config, Paths};
use sentinel::installer::agents::{self, Choice};
use sentinel::installer::{self, Stop, System};
use sentinel::update::fetch::Timeouts;
use sentinel::update::release::Version;
use sentinel::update::{self, Env, Options};
use serde_json::{json, Value};
use sha2::Digest;
use std::ffi::OsString;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::AtomicBool;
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

/// The CLI copies its debug binary (and the widget) on install; link the temp
/// destination to the artifacts already built so the stdin guard only waits for
/// the install itself, not for hundreds of MB of disk copies.
fn prelink_binaries(paths: &Paths) {
    let exe = std::path::PathBuf::from(env!("CARGO_BIN_EXE_sentinel"));
    let bin = paths.home.join(".local/bin");
    std::fs::create_dir_all(&bin).unwrap();
    if exe.is_file() {
        std::os::unix::fs::symlink(&exe, paths.bin_file()).unwrap();
    }
    let widget = exe.with_file_name("sentinel-widget");
    if widget.is_file() {
        std::os::unix::fs::symlink(&widget, bin.join("sentinel-widget")).unwrap();
    }
}

#[test]
fn install_without_flags_integrates_detected_agents_and_never_reads_stdin() {
    let paths = temp_paths("agent-default");
    std::fs::create_dir_all(paths.home.join(".cursor")).unwrap();
    std::fs::create_dir_all(paths.home.join(".config/opencode")).unwrap();
    prelink_binaries(&paths);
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
            Some(empty_bin(&paths).as_os_str().to_owned().as_ref()),
            None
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
            Agent::Claude | Agent::Grok => unreachable!(),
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

    // The other two, integrated: each line says where and what `uninstall` removes.
    let (code, stdout, stderr) = cli_install(&paths, &["--agent", "cursor", "--agent", "opencode"]);
    assert_eq!(code, 0, "stderr: {stderr}");
    for line in [
        claude_line,
        format!(
            "Cursor: hooks beforeSubmitPrompt e stop em {}; o uninstall remove só as entradas do Sentinel",
            cursor_file(&paths).display()
        ),
        format!(
            "opencode: plugin em {}; o uninstall remove o plugin do Sentinel",
            opencode_file(&paths).display()
        ),
    ] {
        assert!(stdout.lines().any(|l| l == line), "{line}\n{stdout}");
    }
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

fn install_default(paths: &Paths) -> installer::Report {
    install(paths, &Choice::default())
}

fn tree_names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn update_reapplies_the_recorded_choice() {
    let paths = temp_paths("agent-update");
    std::fs::create_dir_all(paths.home.join(".config/opencode")).unwrap();
    // Record include cursor (undetected) and skip opencode (detected).
    let first = Choice {
        include: vec![Agent::Cursor],
        skip: vec![Agent::Opencode],
    };
    install(&paths, &first);
    assert!(cursor_file(&paths).is_file());
    assert!(!opencode_file(&paths).exists());
    // Cursor is no longer detected; the recorded include must still apply on update.
    std::fs::remove_dir_all(paths.home.join(".cursor")).unwrap();
    assert!(!cursor_file(&paths).exists());
    assert!(paths.home.join(".config/opencode").is_dir());

    let stub = paths.home.join("stub-bin");
    std::fs::create_dir_all(&stub).unwrap();
    for (name, body) in [
        ("systemctl", "#!/bin/sh\nexit 0\n"),
        ("claude", "#!/bin/sh\necho '2.1.326 (Claude Code)'\n"),
        ("gtk-update-icon-cache", "#!/bin/sh\nexit 0\n"),
    ] {
        let file = stub.join(name);
        std::fs::write(&file, body).unwrap();
        let mut perms = std::fs::metadata(&file).unwrap().permissions();
        std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o755);
        std::fs::set_permissions(&file, perms).unwrap();
    }
    let version = env!("CARGO_PKG_VERSION");
    let tag = format!("v{version}");
    let tarball = format!("sentinel-{tag}-x86_64-linux.tar.gz");
    let real = env!("CARGO_BIN_EXE_sentinel");
    let script = format!(
        "#!/bin/sh\ncase \"$1\" in\n--version) echo \"sentinel {version}\" ;;\ninstall)\n  export HOME='{}'\n  export XDG_CONFIG_HOME=\"$HOME/.config\"\n  export XDG_STATE_HOME=\"$HOME/.local/state\"\n  export XDG_DATA_HOME=\"$HOME/.local/share\"\n  export PATH='{}'\n  unset DISPLAY WAYLAND_DISPLAY DBUS_SESSION_BUS_ADDRESS\n  exec '{}' install\n  ;;\nesac\n",
        paths.home.display(),
        stub.display(),
        real
    );
    let widget = "#!/bin/sh\n";
    let mut builder = tar::Builder::new(flate2::write::GzEncoder::new(
        Vec::new(),
        flate2::Compression::fast(),
    ));
    for (name, body) in [("sentinel", script.as_str()), ("sentinel-widget", widget)] {
        let mut header = tar::Header::new_gnu();
        header.set_size(body.len() as u64);
        header.set_mode(0o755);
        builder
            .append_data(&mut header, name, body.as_bytes())
            .unwrap();
    }
    let bytes = builder.into_inner().unwrap().finish().unwrap();
    let sha = hex::encode(sha2::Sha256::digest(&bytes));

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let routes = [
        (
            "/latest/download/SHA256SUMS".to_string(),
            format!("{sha}  {tarball}\n").into_bytes(),
        ),
        (
            format!("/download/{tag}/SHA256SUMS"),
            format!("{sha}  {tarball}\n").into_bytes(),
        ),
        (format!("/download/{tag}/{tarball}"), bytes.clone()),
    ];
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { break };
            let mut buf = [0u8; 4096];
            let n = stream.read(&mut buf).unwrap_or(0);
            let request = String::from_utf8_lossy(&buf[..n]);
            let path = request.split_whitespace().nth(1).unwrap_or_default();
            let body = routes
                .iter()
                .find(|(route, _)| route == path)
                .map(|(_, body)| body.clone())
                .unwrap_or_default();
            let status = if body.is_empty() { 404 } else { 200 };
            let _ = write!(
                stream,
                "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(&body);
        }
    });

    let tmp = paths.home.join("update-tmp");
    std::fs::create_dir_all(&tmp).unwrap();
    let env = Env {
        base,
        insecure_http: true,
        installed: Version(0, 3, 0),
        platform: ("linux".into(), "x86_64".into()),
        timeouts: Timeouts {
            connect: Duration::from_millis(500),
            read: Duration::from_millis(300),
        },
        tmp_dir: tmp,
    };
    let sys = FakeSystem {
        path: Some(stub.clone().into_os_string()),
    };
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = update::run(
        &Options::default(),
        &env,
        &paths,
        &sys,
        &AtomicBool::new(false),
        &mut out,
        &mut err,
    );
    assert_eq!(
        code,
        0,
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&out),
        String::from_utf8_lossy(&err)
    );
    assert!(
        cursor_file(&paths).is_file(),
        "the recorded include was not reapplied: {}",
        String::from_utf8_lossy(&err)
    );
    assert!(
        !opencode_file(&paths).exists(),
        "the recorded skip was not reapplied"
    );
    let rec = record(&paths);
    assert_eq!(rec["agents"]["include"], json!(["cursor"]));
    assert_eq!(rec["agents"]["skip"], json!(["opencode"]));
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn uninstall_removes_only_what_the_sentinel_added() {
    let paths = temp_paths("agent-uninstall");
    std::fs::create_dir_all(paths.home.join(".cursor")).unwrap();
    let plugins = paths.home.join(".config/opencode/plugins");
    std::fs::create_dir_all(plugins.join("orca-opencode-status-tui")).unwrap();
    std::fs::write(
        plugins.join("orca-opencode-status-tui/tui.js"),
        b"// third-party\n",
    )
    .unwrap();
    std::fs::write(plugins.join("rtk.js"), b"// rtk\n").unwrap();
    let third_party = json!({
        "version": 1,
        "hooks": {
            "preToolUse": [{ "command": "/opt/orca/pre-tool.sh" }],
            "beforeSubmitPrompt": [{ "command": "/opt/orca/prompt.sh" }],
            "stop": [{ "command": "rtk hook stop" }],
            "postToolUse": [{ "command": "rtk hook post" }],
            "beforeShellExecution": [{ "command": "rtk hook shell" }]
        }
    });
    std::fs::write(
        cursor_file(&paths),
        serde_json::to_string_pretty(&third_party).unwrap(),
    )
    .unwrap();
    let plugins_before = tree_names(&plugins);

    install_default(&paths);
    assert!(opencode_file(&paths).is_file());
    assert_ne!(read_json(&cursor_file(&paths)), third_party);
    assert_eq!(
        tree_names(&plugins)
            .into_iter()
            .filter(|n| n != "sentinel.js")
            .collect::<Vec<_>>(),
        plugins_before
    );

    let sys = FakeSystem {
        path: Some(empty_bin(&paths).into_os_string()),
    };
    installer::uninstall(&paths, &sys).unwrap();
    assert_eq!(read_json(&cursor_file(&paths)), third_party);
    assert!(!opencode_file(&paths).exists());
    assert_eq!(tree_names(&plugins), plugins_before);
    assert!(!paths.bin_file().exists());
    assert!(!paths.state_dir.join("install.json").exists());
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn install_twice_is_idempotent_for_every_agent() {
    let paths = temp_paths("agent-twice");
    std::fs::create_dir_all(paths.home.join(".cursor")).unwrap();
    std::fs::create_dir_all(paths.home.join(".config/opencode/plugins")).unwrap();
    let third_party = json!({
        "version": 1,
        "hooks": {
            "beforeSubmitPrompt": [{ "command": "/opt/orca/prompt.sh" }],
            "stop": [{ "command": "rtk hook stop" }]
        }
    });
    std::fs::write(
        cursor_file(&paths),
        serde_json::to_string_pretty(&third_party).unwrap(),
    )
    .unwrap();
    let plugin_dir = paths.home.join(".config/opencode/plugins");
    std::fs::write(plugin_dir.join("third-party.js"), b"// keep\n").unwrap();

    install_default(&paths);
    let settings_first = std::fs::read(paths.home.join(".claude/settings.json")).unwrap();
    let hooks_first = std::fs::read(cursor_file(&paths)).unwrap();
    let plugin_first = std::fs::read(opencode_file(&paths)).unwrap();
    let record_first = record(&paths);
    let names_first = tree_names(&plugin_dir);

    install_default(&paths);
    assert_eq!(
        std::fs::read(paths.home.join(".claude/settings.json")).unwrap(),
        settings_first
    );
    assert_eq!(std::fs::read(cursor_file(&paths)).unwrap(), hooks_first);
    assert_eq!(std::fs::read(opencode_file(&paths)).unwrap(), plugin_first);
    assert_eq!(record(&paths), record_first);
    assert_eq!(tree_names(&plugin_dir), names_first);

    for (event, path) in [
        (
            "PermissionRequest",
            paths.home.join(".claude/settings.json"),
        ),
        ("beforeSubmitPrompt", cursor_file(&paths)),
        ("stop", cursor_file(&paths)),
    ] {
        let value = read_json(&path);
        let entries = value["hooks"][event].as_array().unwrap();
        let ours = entries
            .iter()
            .filter(|entry| {
                entry["command"]
                    .as_str()
                    .is_some_and(|c| c.contains("sentinel"))
                    || entry["hooks"].as_array().is_some_and(|handlers| {
                        handlers.iter().any(|h| {
                            h["command"]
                                .as_str()
                                .is_some_and(|c| c.contains("sentinel"))
                        })
                    })
            })
            .count();
        assert_eq!(ours, 1, "{event}: {value}");
    }
    let rec = record(&paths);
    for agent in ["claude", "cursor", "opencode"] {
        assert!(rec["agents"]["integrated"].get(agent).is_some(), "{rec}");
    }
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn invalid_agent_config_is_not_written_and_others_proceed() {
    // Cursor hooks.json invalid: untouched; Claude and opencode integrated.
    let paths = temp_paths("agent-invalid-cursor");
    std::fs::create_dir_all(paths.home.join(".cursor")).unwrap();
    std::fs::create_dir_all(paths.home.join(".config/opencode")).unwrap();
    let invalid = b"{ \"version\": 1, \"hooks\": { ";
    std::fs::write(cursor_file(&paths), invalid).unwrap();
    let report = install_default(&paths);
    assert_eq!(std::fs::read(cursor_file(&paths)).unwrap(), invalid);
    assert!(opencode_file(&paths).is_file());
    let settings = read_json(&paths.home.join(".claude/settings.json"));
    assert!(settings["hooks"]["Stop"].is_array());
    let warning = report.warnings.join("\n");
    assert!(warning.contains("hooks.json"), "{warning}");
    assert!(warning.contains("JSON"), "{warning}");
    let rec = record(&paths);
    assert!(rec["agents"]["integrated"].get("cursor").is_none());
    assert!(rec["agents"]["integrated"].get("opencode").is_some());
    assert!(rec["agents"]["integrated"].get("claude").is_some());
    let _ = std::fs::remove_dir_all(&paths.home);

    // A failed update keeps the previous integration record so uninstall still knows what we created.
    let paths = temp_paths("agent-invalid-cursor-keeps-record");
    std::fs::create_dir_all(paths.home.join(".cursor")).unwrap();
    install(&paths, &Choice::default());
    let old_cursor = record(&paths)["agents"]["integrated"]["cursor"].clone();
    assert_eq!(old_cursor["created_file"], true, "{old_cursor}");
    std::fs::write(cursor_file(&paths), invalid).unwrap();
    let report = install(&paths, &Choice::default());
    assert!(report.warnings.join("\n").contains("hooks.json"));
    assert_eq!(std::fs::read(cursor_file(&paths)).unwrap(), invalid);
    assert_eq!(record(&paths)["agents"]["integrated"]["cursor"], old_cursor);
    let _ = std::fs::remove_dir_all(&paths.home);

    // opencode plugins path is a file: plugin not written; Claude and Cursor integrated.
    let paths = temp_paths("agent-invalid-opencode");
    std::fs::create_dir_all(paths.home.join(".cursor")).unwrap();
    std::fs::create_dir_all(paths.home.join(".config/opencode")).unwrap();
    std::fs::write(paths.home.join(".config/opencode/plugins"), b"not a dir").unwrap();
    let report = install_default(&paths);
    assert_eq!(
        std::fs::read(paths.home.join(".config/opencode/plugins")).unwrap(),
        b"not a dir"
    );
    assert!(cursor_file(&paths).is_file());
    let warning = report.warnings.join("\n");
    assert!(warning.contains("plugins"), "{warning}");
    let rec = record(&paths);
    assert!(rec["agents"]["integrated"].get("opencode").is_none());
    assert!(rec["agents"]["integrated"].get("cursor").is_some());
    assert!(rec["agents"]["integrated"].get("claude").is_some());
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn cursor_hooks_symlink_stays_a_link_and_target_receives_our_entries() {
    let paths = temp_paths("agent-cursor-symlink");
    let dotfiles = paths.home.join("dotfiles");
    std::fs::create_dir_all(&dotfiles).unwrap();
    let target = dotfiles.join("cursor-hooks.json");
    let third_party = json!({
        "version": 1,
        "hooks": {
            "beforeSubmitPrompt": [{ "command": "/opt/orca/prompt.sh" }],
            "stop": [{ "command": "rtk hook stop" }]
        }
    });
    std::fs::write(&target, serde_json::to_string_pretty(&third_party).unwrap()).unwrap();
    std::fs::create_dir_all(paths.home.join(".cursor")).unwrap();
    let link = cursor_file(&paths);
    std::os::unix::fs::symlink("../dotfiles/cursor-hooks.json", &link).unwrap();

    install_default(&paths);
    let meta = std::fs::symlink_metadata(&link).unwrap();
    assert!(
        meta.file_type().is_symlink(),
        "install replaced the symlink"
    );
    assert_eq!(
        std::fs::read_link(&link).unwrap(),
        std::path::PathBuf::from("../dotfiles/cursor-hooks.json")
    );
    let installed = read_json(&target);
    assert_eq!(installed, read_json(&link));
    assert!(installed["hooks"]["beforeSubmitPrompt"]
        .as_array()
        .unwrap()
        .iter()
        .any(|entry| entry["command"]
            .as_str()
            .is_some_and(|c| c.contains("--agent cursor"))));

    let sys = FakeSystem {
        path: Some(empty_bin(&paths).into_os_string()),
    };
    installer::uninstall(&paths, &sys).unwrap();
    let meta = std::fs::symlink_metadata(&link).unwrap();
    assert!(
        meta.file_type().is_symlink(),
        "uninstall replaced the symlink"
    );
    assert_eq!(read_json(&target), third_party);
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn cursor_hooks_symlink_to_missing_target_removes_created_target_and_keeps_link() {
    for skip in [false, true] {
        let tag = if skip {
            "agent-cursor-dangling-skip"
        } else {
            "agent-cursor-dangling-uninstall"
        };
        let paths = temp_paths(tag);
        std::fs::create_dir_all(paths.home.join(".cursor")).unwrap();
        let link = cursor_file(&paths);
        let target = paths.home.join("dotfiles/cursor-hooks.json");
        assert!(!target.exists());
        std::os::unix::fs::symlink("../dotfiles/cursor-hooks.json", &link).unwrap();

        install_default(&paths);
        let meta = std::fs::symlink_metadata(&link).unwrap();
        assert!(meta.file_type().is_symlink(), "install replaced the link");
        assert_eq!(
            std::fs::read_link(&link).unwrap(),
            std::path::PathBuf::from("../dotfiles/cursor-hooks.json")
        );
        let installed = read_json(&target);
        assert_eq!(installed, read_json(&link));
        assert!(installed["hooks"]["beforeSubmitPrompt"]
            .as_array()
            .unwrap()
            .iter()
            .any(|entry| entry["command"]
                .as_str()
                .is_some_and(|c| c.contains("--agent cursor"))));

        if skip {
            let report = install(
                &paths,
                &Choice {
                    include: Vec::new(),
                    skip: vec![Agent::Cursor],
                },
            );
            assert!(!report.warnings.iter().any(|w| w.contains("Cursor")));
        } else {
            let sys = FakeSystem {
                path: Some(empty_bin(&paths).into_os_string()),
            };
            installer::uninstall(&paths, &sys).unwrap();
        }
        let meta = std::fs::symlink_metadata(&link).unwrap();
        assert!(
            meta.file_type().is_symlink(),
            "{} replaced the symlink",
            if skip { "skip" } else { "uninstall" }
        );
        assert_eq!(
            std::fs::read_link(&link).unwrap(),
            std::path::PathBuf::from("../dotfiles/cursor-hooks.json")
        );
        assert!(
            !target.exists(),
            "{} left the target created by Sentinel",
            if skip { "skip" } else { "uninstall" }
        );
        let _ = std::fs::remove_dir_all(&paths.home);
    }
}

#[test]
fn cursor_hooks_symlink_existing_target_without_third_party_is_kept() {
    let paths = temp_paths("agent-cursor-dangling-existing");
    std::fs::create_dir_all(paths.home.join("dotfiles")).unwrap();
    let target = paths.home.join("dotfiles/cursor-hooks.json");
    let original = json!({ "version": 1 });
    std::fs::write(&target, serde_json::to_string_pretty(&original).unwrap()).unwrap();
    std::fs::create_dir_all(paths.home.join(".cursor")).unwrap();
    let link = cursor_file(&paths);
    std::os::unix::fs::symlink("../dotfiles/cursor-hooks.json", &link).unwrap();

    install_default(&paths);
    let installed = read_json(&target);
    assert!(installed["hooks"]["beforeSubmitPrompt"]
        .as_array()
        .unwrap()
        .iter()
        .any(|entry| entry["command"]
            .as_str()
            .is_some_and(|c| c.contains("--agent cursor"))));

    let sys = FakeSystem {
        path: Some(empty_bin(&paths).into_os_string()),
    };
    installer::uninstall(&paths, &sys).unwrap();
    let meta = std::fs::symlink_metadata(&link).unwrap();
    assert!(
        meta.file_type().is_symlink(),
        "uninstall replaced the symlink"
    );
    assert_eq!(
        std::fs::read_link(&link).unwrap(),
        std::path::PathBuf::from("../dotfiles/cursor-hooks.json")
    );
    assert!(target.is_file(), "uninstall removed an existing target");
    assert_eq!(read_json(&target), original);
    let _ = std::fs::remove_dir_all(&paths.home);
}

const OPENCODE_PLUGIN: &str = include_str!("../src/installer/agents/opencode_plugin.js");

/// A plugins folder with the Orca plugin and another third-party one; returns
/// every file in it with its bytes, in name order.
fn third_party_plugins(paths: &Paths) -> (PathBuf, Vec<(String, Vec<u8>)>) {
    let plugins = paths.home.join(".config/opencode/plugins");
    std::fs::create_dir_all(plugins.join("orca-opencode-status-tui")).unwrap();
    std::fs::write(
        plugins.join("orca-opencode-status-tui/tui.js"),
        b"// orca\n",
    )
    .unwrap();
    std::fs::write(plugins.join("rtk.js"), b"// rtk\n").unwrap();
    let before = plugin_files(&plugins);
    (plugins, before)
}

fn plugin_files(plugins: &Path) -> Vec<(String, Vec<u8>)> {
    let mut files = Vec::new();
    for name in tree_names(plugins) {
        let path = plugins.join(&name);
        if path.is_dir() {
            for inner in tree_names(&path) {
                files.push((
                    format!("{name}/{inner}"),
                    std::fs::read(path.join(&inner)).unwrap(),
                ));
            }
        } else {
            files.push((name, std::fs::read(path).unwrap()));
        }
    }
    files
}

fn without_ours(files: Vec<(String, Vec<u8>)>) -> Vec<(String, Vec<u8>)> {
    files
        .into_iter()
        .filter(|(name, _)| name != "sentinel.js")
        .collect()
}

fn uninstall(paths: &Paths) {
    let sys = FakeSystem {
        path: Some(empty_bin(paths).into_os_string()),
    };
    installer::uninstall(paths, &sys).unwrap();
}

#[test]
fn opencode_install_writes_the_plugin_and_uninstall_removes_it() {
    use std::os::unix::fs::MetadataExt;
    let paths = temp_paths("opencode-plugin");
    std::fs::create_dir_all(paths.home.join(".config/opencode")).unwrap();
    install_default(&paths);
    let file = opencode_file(&paths);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), OPENCODE_PLUGIN);

    // Same content: the file is not rewritten.
    let inode = std::fs::metadata(&file).unwrap().ino();
    install_default(&paths);
    assert_eq!(std::fs::metadata(&file).unwrap().ino(), inode);

    // An older content of ours is replaced.
    std::fs::write(&file, b"// @sentinel-plugin\n// older\n").unwrap();
    install_default(&paths);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), OPENCODE_PLUGIN);

    uninstall(&paths);
    assert!(!file.exists());

    // A file that is no longer what was recorded is not ours to remove.
    install_default(&paths);
    std::fs::write(&file, b"// changed by the owner\n").unwrap();
    uninstall(&paths);
    assert_eq!(std::fs::read(&file).unwrap(), b"// changed by the owner\n");
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn opencode_install_keeps_third_party_plugins() {
    let paths = temp_paths("opencode-third-party");
    let (plugins, before) = third_party_plugins(&paths);
    install_default(&paths);
    assert!(opencode_file(&paths).is_file());
    assert_eq!(without_ours(plugin_files(&plugins)), before);
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn uninstall_keeps_third_party_entries_in_order() {
    let paths = temp_paths("third-party-order");
    let (plugins, before) = third_party_plugins(&paths);
    std::fs::create_dir_all(paths.home.join(".cursor")).unwrap();
    std::fs::write(cursor_file(&paths), CURSOR_THIRD_PARTY).unwrap();
    install_default(&paths);
    uninstall(&paths);
    assert_eq!(plugin_files(&plugins), before);
    assert_eq!(
        read_json(&cursor_file(&paths)).to_string(),
        cursor_third_party().to_string(),
        "same entries, same order"
    );
    let _ = std::fs::remove_dir_all(&paths.home);
}

fn backups(paths: &Paths) -> Vec<(String, Vec<u8>)> {
    let plugins = paths.home.join(".config/opencode/plugins");
    plugin_files(&plugins)
        .into_iter()
        .filter(|(name, _)| name.starts_with("sentinel.js.sentinel-bak-"))
        .collect()
}

#[test]
fn a_plugin_is_marked_and_installed_where_there_was_none() {
    let paths = temp_paths("marker-absent");
    std::fs::create_dir_all(paths.home.join(".config/opencode")).unwrap();
    let report = install_default(&paths);
    let written = std::fs::read_to_string(opencode_file(&paths)).unwrap();
    assert!(written.starts_with("// @sentinel-plugin"), "{written}");
    assert!(backups(&paths).is_empty());
    assert!(!report.warnings.join("\n").contains("sentinel.js"));
    uninstall(&paths);
    assert!(!opencode_file(&paths).exists());
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn a_marked_plugin_is_replaced_without_backup_and_removed() {
    let paths = temp_paths("marker-ours");
    std::fs::create_dir_all(paths.home.join(".config/opencode/plugins")).unwrap();
    std::fs::write(opencode_file(&paths), b"// @sentinel-plugin\n// older\n").unwrap();
    let report = install_default(&paths);
    assert_eq!(
        std::fs::read_to_string(opencode_file(&paths)).unwrap(),
        OPENCODE_PLUGIN
    );
    assert!(backups(&paths).is_empty());
    assert!(!report.warnings.join("\n").contains("sentinel.js"));
    uninstall(&paths);
    assert!(!opencode_file(&paths).exists());
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn a_user_plugin_is_backed_up_with_a_warning_and_never_removed() {
    let paths = temp_paths("marker-theirs");
    let plugins = paths.home.join(".config/opencode/plugins");
    std::fs::create_dir_all(&plugins).unwrap();
    let file = opencode_file(&paths);
    std::fs::write(&file, b"// the user own plugin\n").unwrap();
    let report = install_default(&paths);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), OPENCODE_PLUGIN);
    let kept = backups(&paths);
    assert_eq!(kept.len(), 1, "{kept:?}");
    assert_eq!(kept[0].1, b"// the user own plugin\n");
    let warning = report.warnings.join("\n");
    assert!(warning.contains(&kept[0].0), "{warning}");

    // A file without the marker at uninstall stays, with a warning.
    std::fs::write(&file, b"// replaced by the user\n").unwrap();
    let sys = FakeSystem {
        path: Some(empty_bin(&paths).into_os_string()),
    };
    let report = installer::uninstall(&paths, &sys).unwrap();
    assert_eq!(std::fs::read(&file).unwrap(), b"// replaced by the user\n");
    assert!(report.warnings.join("\n").contains("foi mantido"));
    assert_eq!(backups(&paths), kept);

    let _ = std::fs::remove_dir_all(&paths.home);
}

/// AGE-11: `sentinel.js` as a link to `target`, which holds `content` or, with
/// `None`, does not exist. Install and uninstall leave both as they are.
fn a_linked_plugin_is_left_alone(name: &str, content: Option<&[u8]>) {
    let paths = temp_paths(name);
    let plugins = paths.home.join(".config/opencode/plugins");
    std::fs::create_dir_all(&plugins).unwrap();
    let file = opencode_file(&paths);
    let target = paths.home.join("mine.js");
    if let Some(content) = content {
        std::fs::write(&target, content).unwrap();
    }
    std::os::unix::fs::symlink(&target, &file).unwrap();
    let untouched = || {
        assert_eq!(std::fs::read_link(&file).unwrap(), target);
        assert_eq!(std::fs::read(&target).ok().as_deref(), content);
        assert_eq!(tree_names(&plugins), ["sentinel.js"], "no backup");
    };

    let report = install_default(&paths);
    untouched();
    let warning = report.warnings.join("\n");
    assert!(warning.contains("link simbólico"), "{warning}");
    assert!(warning.contains("apague o link"), "{warning}");
    let summary = report.summary.join("\n");
    assert!(!summary.contains("opencode: plugin"), "{summary}");
    assert!(summary.contains("Claude: hooks"), "{summary}");

    let sys = FakeSystem {
        path: Some(empty_bin(&paths).into_os_string()),
    };
    let report = installer::uninstall(&paths, &sys).unwrap();
    untouched();
    let warning = report.warnings.join("\n");
    assert!(warning.contains("link simbólico"), "{warning}");
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn a_link_to_a_marked_file_is_never_written_or_removed() {
    a_linked_plugin_is_left_alone("link-marked", Some(b"// @sentinel-plugin\n// my edit\n"));
}

#[test]
fn a_link_to_an_unmarked_file_is_never_written_or_removed() {
    a_linked_plugin_is_left_alone("link-unmarked", Some(b"// mine\n"));
}

#[test]
fn a_broken_link_is_never_written_or_removed() {
    a_linked_plugin_is_left_alone("link-broken", None);
}

const CURSOR_THIRD_PARTY: &str = include_str!("fixtures/cursor_hooks_third_party.json");

/// Hooks of Orca and rtk, as they sit in `~/.cursor/hooks.json`.
fn cursor_third_party() -> Value {
    serde_json::from_str(CURSOR_THIRD_PARTY).unwrap()
}

fn cursor_command(paths: &Paths) -> String {
    format!("\"{}\" hook --agent cursor", paths.bin_file().display())
}

#[test]
fn cursor_install_subscribes_only_the_two_non_blocking_events() {
    let paths = temp_paths("cursor-events");
    std::fs::create_dir_all(paths.home.join(".cursor")).unwrap();
    install_default(&paths);
    let ours = json!([{ "command": cursor_command(&paths) }]);
    assert_eq!(
        read_json(&cursor_file(&paths)),
        json!({ "version": 1, "hooks": { "beforeSubmitPrompt": ours, "stop": ours } })
    );
    uninstall(&paths);

    // Beside third-party hooks on blocking events, ours stay out of them.
    std::fs::create_dir_all(paths.home.join(".cursor")).unwrap();
    std::fs::write(cursor_file(&paths), CURSOR_THIRD_PARTY).unwrap();
    install_default(&paths);
    let hooks = read_json(&cursor_file(&paths))["hooks"].clone();
    let subscribed: Vec<&str> = hooks
        .as_object()
        .unwrap()
        .iter()
        .filter(|(_, list)| list.to_string().contains("--agent cursor"))
        .map(|(event, _)| event.as_str())
        .collect();
    assert_eq!(subscribed, ["beforeSubmitPrompt", "stop"]);
    for blocking in ["beforeMCPExecution", "beforeReadFile", "subagentStart"] {
        assert!(hooks.get(blocking).is_none(), "{blocking} was created");
    }
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn cursor_install_keeps_third_party_hooks_in_order() {
    let paths = temp_paths("cursor-third-party");
    std::fs::create_dir_all(paths.home.join(".cursor")).unwrap();
    std::fs::write(cursor_file(&paths), CURSOR_THIRD_PARTY).unwrap();
    install_default(&paths);

    let mut expected = cursor_third_party();
    for event in ["beforeSubmitPrompt", "stop"] {
        expected["hooks"][event]
            .as_array_mut()
            .unwrap()
            .push(json!({ "command": cursor_command(&paths) }));
    }
    assert_eq!(
        read_json(&cursor_file(&paths)).to_string(),
        expected.to_string()
    );

    // An older entry of ours is replaced where it is, between third parties.
    let mut older = expected.clone();
    let list = older["hooks"]["beforeSubmitPrompt"].as_array_mut().unwrap();
    list.pop();
    list.insert(
        1,
        json!({ "command": "\"/old/place/sentinel\" hook --agent cursor" }),
    );
    std::fs::write(cursor_file(&paths), older.to_string()).unwrap();
    install_default(&paths);
    let list = read_json(&cursor_file(&paths))["hooks"]["beforeSubmitPrompt"].clone();
    assert_eq!(list.as_array().unwrap().len(), 3, "{list}");
    assert_eq!(list[1]["command"], cursor_command(&paths));

    uninstall(&paths);
    assert_eq!(
        read_json(&cursor_file(&paths)).to_string(),
        cursor_third_party().to_string()
    );
    let _ = std::fs::remove_dir_all(&paths.home);
}

fn executable(path: &Path, body: &[u8]) {
    std::fs::write(path, body).unwrap();
    let mut perms = std::fs::metadata(path).unwrap().permissions();
    std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o755);
    std::fs::set_permissions(path, perms).unwrap();
}

fn fake_grok_launcher(paths: &Paths) -> (PathBuf, PathBuf) {
    let grok = paths.home.join(".grok/bin/agent-host");
    std::fs::create_dir_all(grok.parent().unwrap()).unwrap();
    executable(&grok, b"#!/bin/sh\n");
    let bin = paths.home.join("grok-bin");
    std::fs::create_dir_all(&bin).unwrap();
    for name in ["cursor-agent", "agent"] {
        std::os::unix::fs::symlink(&grok, bin.join(name)).unwrap();
    }
    (grok, bin)
}

fn install_with_path(paths: &Paths, path: PathBuf) -> installer::Report {
    install_with_path_and_choice(paths, path, &Choice::default())
}

fn install_with_path_and_choice(
    paths: &Paths,
    path: PathBuf,
    choice: &Choice,
) -> installer::Report {
    let sys = FakeSystem {
        path: Some(path.into_os_string()),
    };
    installer::install_with_choice(paths, &Config::default(), &source_bin(paths), &sys, choice)
        .unwrap()
}

fn detected(paths: &Paths, path: &Path) -> Vec<Agent> {
    agents::detect(paths, Some(path.as_os_str()), None)
}

#[test]
fn grok_detected_is_integrated_and_reported() {
    let paths = temp_paths("grok-detected");
    let (_grok, bin) = fake_grok_launcher(&paths);
    let report = install_with_path(&paths, bin);
    assert!(grok_file(&paths).is_file());
    let line = format!(
        "Grok: hooks em {}; o Grok só os roda em pasta confiável; o uninstall remove o arquivo do Sentinel",
        grok_file(&paths).display()
    );
    assert!(report.summary.contains(&line), "{:?}", report.summary);
    assert!(record(&paths)["agents"]["integrated"].get("grok").is_some());
    assert!(!cursor_file(&paths).exists());
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn grok_detection_ignores_other_programs() {
    // A program that is only called `grok`, and a link to one.
    let paths = temp_paths("grok-other-program");
    let bin = paths.home.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    executable(&bin.join("grok"), b"#!/bin/sh\n");
    assert!(detected(&paths, &bin).is_empty());
    let other = paths.home.join("opt/grok-patterns");
    std::fs::create_dir_all(other.parent().unwrap()).unwrap();
    executable(&other, b"#!/bin/sh\n");
    std::fs::remove_file(bin.join("grok")).unwrap();
    std::os::unix::fs::symlink(&other, bin.join("grok")).unwrap();
    assert!(detected(&paths, &bin).is_empty());
    install_with_path(&paths, bin.clone());
    assert!(!paths.home.join(".grok").exists());

    // Each sign on its own: the target of `grok`, the folder, `GROK_HOME`.
    let host = paths.home.join("opt/agent-host-2.0.31");
    executable(&host, b"#!/bin/sh\n");
    std::fs::remove_file(bin.join("grok")).unwrap();
    std::os::unix::fs::symlink(&host, bin.join("grok")).unwrap();
    assert_eq!(detected(&paths, &bin), [Agent::Grok]);
    std::fs::remove_file(bin.join("grok")).unwrap();
    let custom = paths.home.join("grok-custom");
    std::fs::create_dir_all(&custom).unwrap();
    assert_eq!(
        agents::detect(&paths, Some(bin.as_os_str()), Some(&custom)),
        [Agent::Grok]
    );
    std::fs::create_dir_all(paths.home.join(".grok")).unwrap();
    assert_eq!(detected(&paths, &bin), [Agent::Grok]);
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn legacy_cursor_is_detected_beside_grok() {
    let paths = temp_paths("agent-grok-legacy");
    let (_grok, bin) = fake_grok_launcher(&paths);
    assert_eq!(detected(&paths, &bin), [Agent::Grok]);

    // `~/.cursor` does not mean the Cursor on a machine with Grok.
    std::fs::create_dir_all(paths.home.join(".cursor")).unwrap();
    assert_eq!(detected(&paths, &bin), [Agent::Grok]);

    // An installed version does.
    let versions = paths.home.join(".local/share/cursor-agent/versions");
    std::fs::create_dir_all(&versions).unwrap();
    assert_eq!(detected(&paths, &bin), [Agent::Grok], "no version yet");
    std::fs::create_dir_all(versions.join("2026.01.01-abc")).unwrap();
    assert_eq!(detected(&paths, &bin), [Agent::Cursor, Agent::Grok]);
    std::fs::remove_dir_all(&versions).unwrap();

    // So does a launcher that is not Grok, while `agent` is.
    std::fs::remove_file(bin.join("cursor-agent")).unwrap();
    executable(&bin.join("cursor-agent"), b"#!/bin/sh\n");
    assert_eq!(detected(&paths, &bin), [Agent::Cursor, Agent::Grok]);
    install_with_path(&paths, bin);
    assert!(cursor_file(&paths).is_file());
    assert!(grok_file(&paths).is_file());
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn cursor_entries_left_on_a_grok_only_machine_are_kept_and_mentioned() {
    let paths = temp_paths("grok-cursor-leftover");
    std::fs::create_dir_all(paths.home.join(".cursor")).unwrap();
    let report = install(&paths, &Choice::default());
    assert!(!report.warnings.join("\n").contains("--skip-agent cursor"));
    let before = std::fs::read(cursor_file(&paths)).unwrap();

    let (_grok, bin) = fake_grok_launcher(&paths);
    let report = install_with_path(&paths, bin);
    assert_eq!(std::fs::read(cursor_file(&paths)).unwrap(), before);
    let warning = report.warnings.join("\n");
    assert!(warning.contains("--skip-agent cursor"), "{warning}");
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn agent_grok_flag_integrates_undetected() {
    let paths = temp_paths("grok-flag");
    prelink_binaries(&paths);
    assert!(detected(&paths, &empty_bin(&paths)).is_empty());
    let (code, stdout, stderr) = cli_install(&paths, &["--agent", "grok"]);
    assert_eq!(code, 0, "stderr: {stderr}");
    assert!(grok_file(&paths).is_file());
    assert!(stdout.contains("Grok: hooks em "), "{stdout}");
    let rec = record(&paths);
    assert_eq!(rec["agents"]["include"], json!(["grok"]));
    assert!(rec["agents"]["integrated"].get("grok").is_some(), "{rec}");
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn skip_agent_grok_removes_only_grok() {
    let paths = temp_paths("grok-skip");
    let neighbors = grok_neighbors(&paths);
    std::fs::create_dir_all(paths.home.join(".config/opencode")).unwrap();
    prelink_binaries(&paths);
    let (code, _, stderr) = cli_install(&paths, &["--agent", "cursor"]);
    assert_eq!(code, 0, "stderr: {stderr}");
    assert!(grok_file(&paths).is_file(), "the folder detects Grok");
    let cursor = std::fs::read(cursor_file(&paths)).unwrap();
    let plugin = std::fs::read(opencode_file(&paths)).unwrap();

    let (code, stdout, stderr) = cli_install(&paths, &["--skip-agent", "grok"]);
    assert_eq!(code, 0, "stderr: {stderr}");
    assert!(!grok_file(&paths).exists());
    assert_eq!(without_ours_grok(&paths), neighbors);
    assert_eq!(std::fs::read(cursor_file(&paths)).unwrap(), cursor);
    assert_eq!(std::fs::read(opencode_file(&paths)).unwrap(), plugin);
    assert!(!stdout.contains("Grok"), "{stdout}");
    let rec = record(&paths);
    assert_eq!(rec["agents"]["skip"], json!(["grok"]));
    assert!(rec["agents"]["integrated"].get("grok").is_none(), "{rec}");
    // The choice is reapplied on the next install.
    let (code, _, stderr) = cli_install(&paths, &[]);
    assert_eq!(code, 0, "stderr: {stderr}");
    assert!(!grok_file(&paths).exists());
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn grok_is_not_reported_as_unsupported() {
    let paths = temp_paths("grok-supported");
    let (_grok, bin) = fake_grok_launcher(&paths);
    let report = install_with_path(&paths, bin);
    let shown = format!("{:?}{:?}", report.warnings, report.summary);
    assert!(!shown.contains("suportado"), "{shown}");
    let _ = std::fs::remove_dir_all(&paths.home);
}

/// [`FakeSystem`] with `GROK_HOME` set.
struct GrokHome(FakeSystem, PathBuf);

impl System for GrokHome {
    fn claude_version(&self) -> Option<String> {
        self.0.claude_version()
    }
    fn systemctl(&self, args: &[&str]) -> Result<(), String> {
        self.0.systemctl(args)
    }
    fn daemon_active(&self) -> bool {
        self.0.daemon_active()
    }
    fn daemon_enabled(&self) -> bool {
        self.0.daemon_enabled()
    }
    fn update_icon_cache(&self, theme_dir: &Path) -> Result<(), String> {
        self.0.update_icon_cache(theme_dir)
    }
    fn path_var(&self) -> Option<OsString> {
        self.0.path_var()
    }
    fn grok_home(&self) -> Option<PathBuf> {
        Some(self.1.clone())
    }
    fn widget_load_errors(&self, path: &Path) -> Vec<String> {
        self.0.widget_load_errors(path)
    }
    fn has_display(&self) -> bool {
        self.0.has_display()
    }
    fn widget_running(&self) -> bool {
        self.0.widget_running()
    }
    fn stop_widget(&self, path: &Path, which: Stop) -> Result<(), String> {
        self.0.stop_widget(path, which)
    }
    fn start_widget(&self, path: &Path) -> Result<(), String> {
        self.0.start_widget(path)
    }
}

fn grok_home_system(paths: &Paths, grok_home: &Path) -> GrokHome {
    let path = Some(empty_bin(paths).into_os_string());
    GrokHome(FakeSystem { path }, grok_home.to_path_buf())
}

fn grok_choice() -> Choice {
    Choice {
        include: vec![Agent::Grok],
        skip: Vec::new(),
    }
}

fn grok_file(paths: &Paths) -> PathBuf {
    paths.home.join(".grok/hooks/sentinel.json")
}

/// A hooks folder with the files of two other programs.
fn grok_neighbors(paths: &Paths) -> Vec<(String, Vec<u8>)> {
    let hooks = paths.home.join(".grok/hooks");
    std::fs::create_dir_all(&hooks).unwrap();
    std::fs::write(
        hooks.join("orca-status.json"),
        br#"{"hooks":{"Stop":[{"hooks":[{"type":"command","command":"/opt/orca/grok.sh"}]}]}}"#,
    )
    .unwrap();
    std::fs::write(hooks.join("other.json"), b"{}\n").unwrap();
    plugin_files(&hooks)
}

#[test]
fn grok_install_writes_only_its_file() {
    let paths = temp_paths("grok-write");
    let neighbors = grok_neighbors(&paths);
    install(&paths, &grok_choice());
    let command = format!(
        "\"{}\" hook --agent grok || true",
        paths.bin_file().display()
    );
    let entry = json!([{ "hooks": [{ "type": "command", "command": command, "timeout": 5 }] }]);
    assert_eq!(
        read_json(&grok_file(&paths)),
        json!({ "hooks": {
            "UserPromptSubmit": entry,
            "Stop": entry,
            "StopFailure": entry,
            "StopCancelled": entry,
        } })
    );
    assert_eq!(
        without_ours_grok(&paths),
        neighbors,
        "another hook file changed"
    );
    assert!(!cursor_file(&paths).exists());
    assert_eq!(
        record(&paths)["agents"]["integrated"]["grok"],
        json!({ "file": grok_file(&paths).display().to_string() })
    );
    let _ = std::fs::remove_dir_all(&paths.home);
}

fn without_ours_grok(paths: &Paths) -> Vec<(String, Vec<u8>)> {
    plugin_files(&paths.home.join(".grok/hooks"))
        .into_iter()
        .filter(|(name, _)| name != "sentinel.json")
        .collect()
}

#[test]
fn grok_install_honours_grok_home() {
    let paths = temp_paths("grok-env");
    let custom = paths.home.join("grok-custom");
    let file = custom.join("hooks/sentinel.json");
    let sys = grok_home_system(&paths, &custom);
    let run = |sys: &dyn System, choice: &Choice| {
        installer::install_with_choice(&paths, &Config::default(), &source_bin(&paths), sys, choice)
            .unwrap()
    };
    run(&sys, &grok_choice());
    assert!(file.is_file());
    assert!(!paths.home.join(".grok").exists());
    assert_eq!(
        record(&paths)["agents"]["integrated"]["grok"]["file"],
        file.display().to_string()
    );
    // `uninstall` goes to the recorded file, even without the variable.
    let plain = FakeSystem {
        path: Some(empty_bin(&paths).into_os_string()),
    };
    installer::uninstall(&paths, &plain).unwrap();
    assert!(!file.exists());

    // A relative value is not a folder to write to.
    let relative = grok_home_system(&paths, Path::new("relative"));
    run(&relative, &grok_choice());
    assert!(grok_file(&paths).is_file());

    // The folder changed: the file of the old one goes.
    run(&sys, &grok_choice());
    assert!(file.is_file());
    assert!(!grok_file(&paths).exists());
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn grok_install_keeps_third_party_files() {
    let paths = temp_paths("grok-neighbors");
    let neighbors = grok_neighbors(&paths);
    std::fs::create_dir_all(paths.home.join(".cursor")).unwrap();
    std::fs::write(cursor_file(&paths), CURSOR_THIRD_PARTY).unwrap();
    let choice = Choice {
        include: vec![Agent::Grok],
        skip: vec![Agent::Cursor],
    };
    install(&paths, &choice);
    assert_eq!(without_ours_grok(&paths), neighbors);
    assert_eq!(
        read_json(&cursor_file(&paths)),
        serde_json::from_str::<Value>(CURSOR_THIRD_PARTY).unwrap()
    );
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn grok_symlink_is_never_touched() {
    let ours = br#"{"hooks":{"Stop":[{"hooks":[{"command":"/x/sentinel hook --agent grok"}]}]}}"#;
    for (tag, content) in [
        ("ours", Some(ours.as_slice())),
        ("theirs", Some(b"{}\n".as_slice())),
        ("broken", None),
    ] {
        let paths = temp_paths(&format!("grok-link-{tag}"));
        let target = paths.home.join("dotfiles/sentinel.json");
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        if let Some(content) = content {
            std::fs::write(&target, content).unwrap();
        }
        let file = grok_file(&paths);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(&target, &file).unwrap();
        let intact = |step: &str| {
            assert_eq!(std::fs::read_link(&file).unwrap(), target, "{tag} {step}");
            assert_eq!(
                std::fs::read(&target).ok().as_deref(),
                content,
                "{tag} {step}"
            );
            assert_eq!(tree_names(file.parent().unwrap()), ["sentinel.json"]);
        };
        let report = install(&paths, &grok_choice());
        intact("install");
        let warning = report.warnings.join("\n");
        assert!(warning.contains("sentinel.json é um link"), "{warning}");
        assert!(warning.contains("apague o link"), "{warning}");
        assert!(record(&paths)["agents"]["integrated"].get("grok").is_none());
        let sys = FakeSystem {
            path: Some(empty_bin(&paths).into_os_string()),
        };
        let report = installer::uninstall(&paths, &sys).unwrap();
        intact("uninstall");
        let warning = report.warnings.join("\n");
        assert!(warning.contains("sentinel.json é um link"), "{warning}");
        let _ = std::fs::remove_dir_all(&paths.home);
    }
}

#[test]
fn grok_foreign_file_is_backed_up_and_kept() {
    let mixed = br#"{"hooks":{"Stop":[{"hooks":[
        {"type":"command","command":"\"/x/sentinel\" hook --agent grok || true"},
        {"type":"command","command":"/opt/mine.sh"}]}]}}"#;
    for (tag, content) in [
        ("mixed", mixed.as_slice()),
        ("invalid", b"not json".as_slice()),
    ] {
        let paths = temp_paths(&format!("grok-foreign-{tag}"));
        let file = grok_file(&paths);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, content).unwrap();

        let sys = FakeSystem {
            path: Some(empty_bin(&paths).into_os_string()),
        };
        let report = installer::uninstall(&paths, &sys).unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), content, "{tag}");
        assert!(report.warnings.join("\n").contains("mantido"), "{tag}");

        let report = install(&paths, &grok_choice());
        assert!(
            report.warnings.join("\n").contains("sentinel-bak-"),
            "{tag}"
        );
        let names = tree_names(file.parent().unwrap());
        let backup = names
            .iter()
            .find(|name| name.starts_with("sentinel.json.sentinel-bak-"))
            .unwrap_or_else(|| panic!("{tag}: {names:?}"));
        assert!(!backup.ends_with(".json"), "{backup}");
        assert_eq!(
            std::fs::read(file.with_file_name(backup)).unwrap(),
            content,
            "{tag}"
        );
        assert!(read_json(&file)["hooks"]["Stop"].is_array(), "{tag}");
        let _ = std::fs::remove_dir_all(&paths.home);
    }
}

#[test]
fn grok_install_is_idempotent() {
    let paths = temp_paths("grok-twice");
    let neighbors = grok_neighbors(&paths);
    install(&paths, &grok_choice());
    let first = std::fs::read(grok_file(&paths)).unwrap();
    let names = tree_names(&paths.home.join(".grok/hooks"));
    let record_first = record(&paths);
    install(&paths, &grok_choice());
    assert_eq!(std::fs::read(grok_file(&paths)).unwrap(), first);
    assert_eq!(tree_names(&paths.home.join(".grok/hooks")), names);
    assert_eq!(record(&paths), record_first);
    assert_eq!(without_ours_grok(&paths), neighbors);
    let _ = std::fs::remove_dir_all(&paths.home);
}

#[test]
fn grok_uninstall_removes_only_ours() {
    let paths = temp_paths("grok-uninstall");
    let neighbors = grok_neighbors(&paths);
    install(&paths, &grok_choice());
    let sys = FakeSystem {
        path: Some(empty_bin(&paths).into_os_string()),
    };
    installer::uninstall(&paths, &sys).unwrap();
    assert!(!grok_file(&paths).exists());
    assert_eq!(plugin_files(&paths.home.join(".grok/hooks")), neighbors);
    let _ = std::fs::remove_dir_all(&paths.home);
}
