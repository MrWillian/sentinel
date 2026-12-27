//! SIGINT while the Orca workspace lookup is hung (AD-068 review).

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

impl Guard {
    fn wait_exit(&mut self, within: Duration) -> Option<std::process::ExitStatus> {
        let t = Instant::now();
        loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                return Some(status);
            }
            if t.elapsed() >= within {
                return None;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        for file in ["cli.pid", "child.pid"] {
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

fn read_pid(path: &Path) -> Option<i32> {
    std::fs::read_to_string(path).ok()?.trim().parse().ok()
}

#[tokio::test(flavor = "multi_thread")]
async fn ctrl_c_during_a_hung_orca_query_exits_under_one_second_and_kills_the_group() {
    let paths = temp_paths("sigint-query");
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
         sleep 60 &\n\
         echo $! > \"$dir/child.pid\"\n\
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
            "unix:path=/nonexistent/sentinel-sigint-test-bus",
        )
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut guard = Guard {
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

    let cli_pid_file = cli_dir.join("cli.pid");
    let child_pid_file = cli_dir.join("child.pid");
    let started = Instant::now();
    loop {
        if cli_dir.join("calls.log").exists()
            && read_pid(&cli_pid_file).is_some()
            && read_pid(&child_pid_file).is_some()
        {
            break;
        }
        assert!(
            started.elapsed() < Duration::from_secs(3),
            "the Orca query did not start"
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let cli_pid = read_pid(&cli_pid_file).expect("cli.pid has the CLI pid");
    let child_pid = read_pid(&child_pid_file).expect("child.pid has the child pid");

    let signal_at = Instant::now();
    unsafe { libc::kill(guard.child.id() as libc::pid_t, libc::SIGINT) };
    let status = guard
        .wait_exit(Duration::from_secs(2))
        .expect("daemon did not exit after SIGINT");
    let elapsed = signal_at.elapsed();
    assert!(
        elapsed < Duration::from_secs(1),
        "daemon took {elapsed:?} after SIGINT"
    );
    assert!(status.success(), "{status:?}");

    // The daemon waited for the CLI, so no zombie stays; the child dies with
    // the process group (it may stay a zombie until reaped).
    assert_eq!(process_state(cli_pid), None);
    let started = Instant::now();
    while !matches!(process_state(child_pid).as_deref(), None | Some("Z")) {
        assert!(
            started.elapsed() < Duration::from_secs(1),
            "the CLI's child is still running: {:?}",
            process_state(child_pid)
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}
