//! Runs `sentinel.js` with `node` against a fake opencode context.

use super::{temp_paths, TOKEN};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::Mutex;

/// Loads the plugin and feeds it `scenario.streams`: one list of events for each
/// time it subscribes. Each thing the plugin does is one JSON line on stdout.
const HARNESS: &str = r#"
import { readFileSync } from "node:fs"
const plugin = (await import("./sentinel.mjs")).default
const scenario = JSON.parse(readFileSync("./scenario.json", "utf8"))
const say = (line) => console.log(JSON.stringify(line))
let consumed = 0
setInterval(() => {}, 1000)

// One server: each session and each pending request belong to one directory.
const directoryOf = (sessionID) => scenario.sessions?.[sessionID] ?? "/p/demo"
const open = new Map((scenario.pending ?? []).map((p) => [p.id, p]))
const emitted = new Set()

// One plugin instance per directory; every instance gets every event.
for (const directory of scenario.instances ?? ["/p/demo"]) {
  const streams = structuredClone(scenario.streams)
  const mine = (sessionID) => directoryOf(sessionID) === directory
  plugin.setup({
    location: { directory },
    event: {
      subscribe() {
        const events = streams.shift() ?? []
        const last = streams.length === 0
        return (async function* () {
          for (const event of events) {
            if (event.type === "permission.asked" && !emitted.has(event.data.id)) {
              emitted.add(event.data.id)
              open.set(event.data.id, event.data)
            }
            yield event
            say({ consumed: ++consumed })
          }
          if (last) await new Promise(() => {})
        })()
      },
    },
    session: { get: async ({ sessionID }) => ({ id: sessionID, location: { directory: directoryOf(sessionID) } }) },
    permission: {
      list: async ({ sessionID }) =>
        mine(sessionID) ? [...open.values()].filter((p) => p.sessionID === sessionID) : [],
      reply: async (input) => {
        if (!mine(input.sessionID) || scenario.refuse) {
          say({ refused: input.requestID, from: directory })
          throw new Error(`Permission request not found: ${input.requestID}`)
        }
        open.delete(input.requestID)
        say({ reply: input })
      },
    },
  })
}
"#;

pub struct Plugin {
    child: Child,
    pub lines: Arc<Mutex<Vec<Value>>>,
    home: PathBuf,
}

impl Plugin {
    /// Runs the plugin with `HOME` holding the Sentinel token and port.
    pub async fn start(tag: &str, port: u16, scenario: Value) -> Plugin {
        let home = temp_paths(tag).home;
        let config = home.join(".config/sentinel");
        std::fs::create_dir_all(&config).unwrap();
        std::fs::write(config.join("token"), TOKEN).unwrap();
        std::fs::write(
            config.join("config.json"),
            json!({ "port": port }).to_string(),
        )
        .unwrap();
        std::fs::write(
            home.join("sentinel.mjs"),
            include_str!("../../src/installer/agents/opencode_plugin.js"),
        )
        .unwrap();
        std::fs::write(home.join("harness.mjs"), HARNESS).unwrap();
        std::fs::write(home.join("scenario.json"), scenario.to_string()).unwrap();
        let mut child = Command::new("node")
            .arg("harness.mjs")
            .current_dir(&home)
            .env("HOME", &home)
            .env_remove("XDG_CONFIG_HOME")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .expect("node is in the development image");
        let lines = Arc::new(Mutex::new(Vec::new()));
        let mut stdout = BufReader::new(child.stdout.take().unwrap()).lines();
        let sink = lines.clone();
        tokio::spawn(async move {
            while let Ok(Some(line)) = stdout.next_line().await {
                let line = serde_json::from_str(&line).unwrap_or(Value::String(line));
                sink.lock().await.push(line);
            }
        });
        Plugin { child, lines, home }
    }

    /// Like `start`, but with a regular token file and a test copy of the
    /// plugin whose `/proc/net/tcp` path points at the scenario fixture.
    pub async fn start_with_proc_table(tag: &str, port: u16, scenario: Value) -> Plugin {
        Self::start_prepared(tag, port, scenario, false).await
    }

    /// Like `start`, but the token file is a FIFO with no writer: any open of
    /// the token blocks, proving the check returned before reading it. With
    /// `scenario.procNetTcp`, only the test copy of sentinel.mjs uses it.
    pub async fn start_with_fifo_token(tag: &str, port: u16, scenario: Value) -> Plugin {
        Self::start_prepared(tag, port, scenario, true).await
    }

    async fn start_prepared(tag: &str, port: u16, scenario: Value, fifo_token: bool) -> Plugin {
        let home = temp_paths(tag).home;
        let config = home.join(".config/sentinel");
        std::fs::create_dir_all(&config).unwrap();
        let token = config.join("token");
        if fifo_token {
            let path = std::ffi::CString::new(token.to_str().unwrap()).unwrap();
            let rc = unsafe { libc::mkfifo(path.as_ptr(), 0o600) };
            assert_eq!(rc, 0, "mkfifo: {}", std::io::Error::last_os_error());
        } else {
            std::fs::write(&token, TOKEN).unwrap();
        }
        std::fs::write(
            config.join("config.json"),
            json!({ "port": port }).to_string(),
        )
        .unwrap();
        let mut source = include_str!("../../src/installer/agents/opencode_plugin.js").to_string();
        if let Some(path) = scenario.get("procNetTcp").and_then(Value::as_str) {
            let quoted = serde_json::to_string(path).unwrap();
            source = source.replace("\"/proc/net/tcp\"", &quoted);
        }
        std::fs::write(home.join("sentinel.mjs"), source).unwrap();
        std::fs::write(home.join("harness.mjs"), HARNESS).unwrap();
        std::fs::write(home.join("scenario.json"), scenario.to_string()).unwrap();
        let mut child = Command::new("node")
            .arg("harness.mjs")
            .current_dir(&home)
            .env("HOME", &home)
            .env_remove("XDG_CONFIG_HOME")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .expect("node is in the development image");
        let lines = Arc::new(Mutex::new(Vec::new()));
        let mut stdout = BufReader::new(child.stdout.take().unwrap()).lines();
        let sink = lines.clone();
        tokio::spawn(async move {
            while let Ok(Some(line)) = stdout.next_line().await {
                let line = serde_json::from_str(&line).unwrap_or(Value::String(line));
                sink.lock().await.push(line);
            }
        });
        Plugin { child, lines, home }
    }

    pub async fn wait_line(&self, wanted: Value) {
        let start = Instant::now();
        loop {
            let lines = self.lines.lock().await.clone();
            if lines.contains(&wanted) {
                return;
            }
            assert!(
                start.elapsed() < Duration::from_secs(10),
                "no {wanted} in {lines:?}"
            );
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    pub async fn wait_line_within(&self, wanted: Value, within: Duration) {
        let start = Instant::now();
        loop {
            let lines = self.lines.lock().await.clone();
            if lines.contains(&wanted) {
                return;
            }
            assert!(
                start.elapsed() < within,
                "no {wanted} within {within:?} in {lines:?}"
            );
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    pub async fn replies(&self) -> Vec<Value> {
        let lines = self.lines.lock().await;
        lines
            .iter()
            .filter_map(|l| l.get("reply").cloned())
            .collect()
    }

    /// Stops the plugin and returns what it wrote on stderr. It must be running.
    pub async fn stop(mut self) -> String {
        assert!(self.child.try_wait().unwrap().is_none(), "the plugin died");
        self.child.kill().await.unwrap();
        let mut errors = String::new();
        self.child
            .stderr
            .take()
            .unwrap()
            .read_to_string(&mut errors)
            .await
            .unwrap();
        let _ = std::fs::remove_dir_all(&self.home);
        errors
    }
}
