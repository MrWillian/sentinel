//! The `sentinel.js` plugin, run by `node` against a fake opencode context and a
//! fake daemon on 127.0.0.1 (AGE-06, AGE-14). The context has the shapes
//! measured on the real server: event bodies in `data`, and `session.get`
//! answering with `location.directory`.

mod common;

use common::*;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;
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
plugin.setup({
  event: {
    subscribe() {
      const events = scenario.streams.shift() ?? []
      const last = scenario.streams.length === 0
      return (async function* () {
        for (const event of events) {
          yield event
          say({ consumed: ++consumed })
        }
        if (last) await new Promise(() => {})
      })()
    },
  },
  session: { get: async ({ sessionID }) => ({ id: sessionID, location: { directory: "/p/demo" } }) },
  permission: {
    list: async ({ sessionID }) => (scenario.pending ?? []).filter((p) => p.sessionID === sessionID),
    reply: async (input) => say({ reply: input }),
  },
})
"#;

/// Answer of the fake daemon to one post; `None` holds the request open.
type Answer = fn(&Value) -> Option<Value>;

struct FakeDaemon {
    port: u16,
    bodies: Arc<Mutex<Vec<Value>>>,
    auth: Arc<Mutex<Vec<String>>>,
}

async fn fake_daemon(answer: Answer) -> FakeDaemon {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let bodies = Arc::new(Mutex::new(Vec::new()));
    let auth = Arc::new(Mutex::new(Vec::new()));
    let (seen, tokens) = (bodies.clone(), auth.clone());
    tokio::spawn(async move {
        loop {
            let (mut socket, _) = listener.accept().await.unwrap();
            let (seen, tokens) = (seen.clone(), tokens.clone());
            tokio::spawn(async move {
                let mut raw = Vec::new();
                let mut chunk = [0u8; 4096];
                let body = loop {
                    let n = socket.read(&mut chunk).await.unwrap_or(0);
                    if n == 0 {
                        return;
                    }
                    raw.extend_from_slice(&chunk[..n]);
                    let text = String::from_utf8_lossy(&raw).into_owned();
                    let Some((head, body)) = text.split_once("\r\n\r\n") else {
                        continue;
                    };
                    let head = head.to_ascii_lowercase();
                    let length: usize = head
                        .split("content-length:")
                        .nth(1)
                        .and_then(|l| l.lines().next())
                        .and_then(|l| l.trim().parse().ok())
                        .unwrap_or(0);
                    if body.len() >= length {
                        assert!(head.starts_with("post /v1/agents/opencode/event "));
                        let bearer = head
                            .split("authorization: bearer ")
                            .nth(1)
                            .and_then(|l| l.lines().next())
                            .unwrap_or_default()
                            .to_string();
                        tokens.lock().await.push(bearer);
                        break serde_json::from_str::<Value>(body).unwrap();
                    }
                };
                seen.lock().await.push(body.clone());
                match answer(&body) {
                    Some(reply) => {
                        let reply = reply.to_string();
                        let response = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",
                            reply.len()
                        );
                        let _ = socket.write_all(response.as_bytes()).await;
                    }
                    None => std::future::pending::<()>().await,
                }
            });
        }
    });
    FakeDaemon { port, bodies, auth }
}

struct Plugin {
    child: Child,
    lines: Arc<Mutex<Vec<Value>>>,
    home: PathBuf,
}

impl Plugin {
    /// Runs the plugin with `HOME` holding the Sentinel token and port.
    async fn start(tag: &str, port: u16, scenario: Value) -> Plugin {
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
            include_str!("../src/installer/agents/opencode_plugin.js"),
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

    async fn wait_line(&self, wanted: Value) {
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

    async fn replies(&self) -> Vec<Value> {
        let lines = self.lines.lock().await;
        lines
            .iter()
            .filter_map(|l| l.get("reply").cloned())
            .collect()
    }

    /// Stops the plugin and returns what it wrote on stderr. It must be running.
    async fn stop(mut self) -> String {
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

fn started(session: &str) -> Value {
    json!({ "id": format!("evt_start_{session}"), "type": "session.execution.started",
            "data": { "sessionID": session } })
}

fn asked(id: &str) -> Value {
    json!({ "id": format!("evt_{id}"), "type": "permission.asked",
            "data": { "id": id, "sessionID": "ses_a", "action": "shell",
                      "resources": ["ls"], "save": ["ls *"] } })
}

fn posted_requests(bodies: &[Value]) -> Vec<String> {
    let mut ids: Vec<String> = bodies
        .iter()
        .filter(|b| b["event"]["type"] == "permission.asked")
        .map(|b| b["event"]["data"]["id"].as_str().unwrap().to_string())
        .collect();
    ids.sort();
    ids
}

#[tokio::test(flavor = "multi_thread")]
async fn plugin_drops_the_event_silently_without_daemon() {
    // A port nobody listens on.
    let port = TcpListener::bind("127.0.0.1:0")
        .await
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let events = json!([started("ses_a"), asked("per_a"), started("ses_b")]);
    let plugin = Plugin::start("plugin-down", port, json!({ "streams": [events] })).await;
    plugin.wait_line(json!({ "consumed": 3 })).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(plugin.replies().await.is_empty());
    let lines = plugin.lines.lock().await.clone();
    assert!(lines.iter().all(Value::is_object), "it printed: {lines:?}");
    assert_eq!(plugin.stop().await, "");
}

#[tokio::test(flavor = "multi_thread")]
async fn plugin_relists_pending_permissions_on_reconnect_without_duplicates() {
    // The daemon keeps every request open, as while nobody has decided.
    let daemon =
        fake_daemon(|body| (body["event"]["type"] != "permission.asked").then(|| json!({}))).await;
    let data = |id: &str| asked(id)["data"].clone();
    let scenario = json!({
        // The first stream ends after the first request: the plugin reconnects.
        "streams": [[started("ses_a"), asked("per_a")], []],
        "pending": [data("per_a"), data("per_b")],
    });
    let plugin = Plugin::start("plugin-relist", daemon.port, scenario).await;
    let start = Instant::now();
    while posted_requests(&daemon.bodies.lock().await).len() < 2 {
        assert!(start.elapsed() < Duration::from_secs(10), "never relisted");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    tokio::time::sleep(Duration::from_millis(300)).await;
    let bodies = daemon.bodies.lock().await.clone();
    assert_eq!(posted_requests(&bodies), ["per_a", "per_b"]);
    // The envelope carries what the event does not.
    let relisted = bodies
        .iter()
        .find(|b| b["event"]["data"]["id"] == "per_b")
        .unwrap();
    assert_eq!(relisted["directory"], "/p/demo");
    assert!(relisted["agent_pid"].as_u64().unwrap() > 0);
    assert!(relisted["agent_starttime"].as_u64().unwrap() > 0);
    assert!(daemon.auth.lock().await.iter().all(|t| t == TOKEN));
    assert_eq!(plugin.stop().await, "");
}

#[tokio::test(flavor = "multi_thread")]
async fn plugin_does_not_reply_when_the_decision_is_null() {
    let daemon = fake_daemon(|body| {
        Some(match body["event"]["data"]["id"].as_str() {
            Some("per_null") => json!({ "decision": null }),
            _ => json!({ "decision": "once" }),
        })
    })
    .await;
    // The second request is the control: its reply proves replies are seen.
    let events = json!([asked("per_null"), asked("per_yes")]);
    let plugin = Plugin::start("plugin-null", daemon.port, json!({ "streams": [events] })).await;
    let reply = json!({ "sessionID": "ses_a", "requestID": "per_yes", "decision": "once" });
    plugin.wait_line(json!({ "reply": reply })).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(plugin.replies().await, [reply]);
    assert_eq!(plugin.stop().await, "");
}
