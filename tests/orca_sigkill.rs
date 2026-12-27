//! SIGKILL of the daemon during a hung Orca workspace query (AD-068 review).

mod common;

use common::*;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

struct Guard {
    child: Child,
    home: PathBuf,
    cli_dir: PathBuf,
}

impl Drop for Guard {
    fn drop(&mut self) {
        for file in ["cli.pid", "child.pid", "grandchild.pid"] {
            if let Some(pid) = read_pid(&self.cli_dir.join(file)) {
                unsafe { libc::kill(pid, libc::SIGKILL) };
            }
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.home);
    }
}

fn process_state(pid: i32) -> Option<String> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let rest = &stat[stat.rfind(')')? + 1..];
    rest.split_whitespace().next().map(str::to_string)
}

fn process_group(pid: i32) -> Option<i32> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let rest = &stat[stat.rfind(')')? + 1..];
    rest.split_whitespace().nth(2)?.parse().ok()
}

fn live_in_group(pgid: i32) -> Vec<i32> {
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir("/proc") else {
        return out;
    };
    for entry in entries.flatten() {
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|n| n.parse::<i32>().ok())
        else {
            continue;
        };
        if process_group(pid) == Some(pgid)
            && !matches!(process_state(pid).as_deref(), None | Some("Z"))
        {
            out.push(pid);
        }
    }
    out
}

fn read_pid(path: &Path) -> Option<i32> {
    std::fs::read_to_string(path).ok()?.trim().parse().ok()
}

#[tokio::test(flavor = "multi_thread")]
async fn sigkill_of_the_daemon_kills_the_whole_cli_tree() {
    let paths = temp_paths("sigkill-query");
    let cli_dir = paths.home.join("orca-bin");
    std::fs::create_dir_all(&paths.config_dir).unwrap();
    std::fs::create_dir_all(&cli_dir).unwrap();
    let port = {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.local_addr().unwrap().port()
    };
    std::fs::write(
        paths.config_file(),
        serde_json::json!({"port": port, "timeout_secs": 30}).to_string(),
    )
    .unwrap();
    let cli = cli_dir.join("orca");
    std::fs::write(
        &cli,
        "#!/bin/sh\n\
         dir=$(dirname \"$0\")\n\
         printf '%s\\n' \"$*\" >> \"$dir/calls.log\"\n\
         echo $$ > \"$dir/cli.pid\"\n\
         sh -c 'echo $$ > \"$1/child.pid\"; sleep 60 & echo $! > \"$1/grandchild.pid\"; wait' sh \"$dir\" &\n\
         wait\n",
    )
    .unwrap();
    std::fs::set_permissions(&cli, std::fs::Permissions::from_mode(0o755)).unwrap();

    let child = Command::new(env!("CARGO_BIN_EXE_sentinel"))
        .arg("daemon")
        .env_clear()
        .env("PATH", std::env::var("PATH").unwrap_or_default())
        .env("HOME", &paths.home)
        .env("ORCA_CLI_BIN_DIR", &cli_dir)
        .env(
            "DBUS_SESSION_BUS_ADDRESS",
            "unix:path=/nonexistent/sentinel-sigkill-test-bus",
        )
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let guard = Guard {
        child,
        home: paths.home.clone(),
        cli_dir: cli_dir.clone(),
    };
    let addr: std::net::SocketAddr = ([127, 0, 0, 1], port).into();
    let ready = Instant::now();
    let auth = loop {
        if let Ok(token) = std::fs::read_to_string(paths.token_file()) {
            let auth = format!("Bearer {}", token.trim());
            if tokio::net::TcpStream::connect(addr).await.is_ok() {
                let (status, _) = http(addr, "GET", "/v1/health", Some(&auth), None).await;
                if status == 200 {
                    break auth;
                }
            }
        }
        assert!(ready.elapsed() < Duration::from_secs(5), "daemon not ready");
        tokio::time::sleep(Duration::from_millis(20)).await;
    };

    let body = serde_json::json!({
        "session_id": "s1",
        "cwd": "/home/user/demo",
        "hook_event": "UserPromptSubmit",
        "origin": {"kind": "orca", "id": "w-hung"},
    })
    .to_string();
    let (status, _) = http(addr, "POST", "/v1/event", Some(&auth), Some(&body)).await;
    assert_eq!(status, 202);

    let started = Instant::now();
    loop {
        if cli_dir.join("calls.log").exists()
            && read_pid(&cli_dir.join("cli.pid")).is_some()
            && read_pid(&cli_dir.join("child.pid")).is_some()
            && read_pid(&cli_dir.join("grandchild.pid")).is_some()
        {
            break;
        }
        assert!(
            started.elapsed() < Duration::from_secs(3),
            "the Orca query tree did not start"
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let cli_pid = read_pid(&cli_dir.join("cli.pid")).expect("cli.pid");
    let child_pid = read_pid(&cli_dir.join("child.pid")).expect("child.pid");
    let grandchild_pid = read_pid(&cli_dir.join("grandchild.pid")).expect("grandchild.pid");

    unsafe { libc::kill(guard.child.id() as libc::pid_t, libc::SIGKILL) };
    let mut guard = guard;
    let killed = Instant::now();
    while guard.child.try_wait().unwrap().is_none() {
        assert!(
            killed.elapsed() < Duration::from_secs(2),
            "the daemon did not die after SIGKILL"
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    }

    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        let states = [cli_pid, child_pid, grandchild_pid].map(process_state);
        let gone = states
            .iter()
            .all(|state| matches!(state.as_deref(), None | Some("Z")));
        let live = live_in_group(cli_pid);
        if gone && live.is_empty() {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "processes survived the daemon SIGKILL: cli={:?} child={:?} grandchild={:?} live_group={live:?}",
            states[0],
            states[1],
            states[2]
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let _ = std::fs::remove_dir_all(&cli_dir);
}
