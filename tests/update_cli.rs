//! `sentinel update` against a local release server and a fake system (UPD-01 to UPD-37).
//! Nothing here reaches the real network, the graphical session, `~/.local/bin` or systemd.

use sentinel::config::Paths;
use sentinel::installer::{Stop, System};
use sentinel::update::fetch::Timeouts;
use sentinel::update::release::Version;
use sentinel::update::{run, Env, Options};
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const TARBALL: &str = "sentinel-v0.4.0-x86_64-linux.tar.gz";

/// A local release server: path to (status, body); counts and records every request path.
struct Server {
    base: String,
    hits: Arc<Mutex<Vec<String>>>,
}

impl Server {
    fn start(routes: Vec<(String, u16, Vec<u8>)>) -> Server {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let hits = Arc::new(Mutex::new(Vec::new()));
        let seen = hits.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { return };
                let (routes, seen) = (routes.clone(), seen.clone());
                std::thread::spawn(move || {
                    let mut buf = [0u8; 4096];
                    let n = stream.read(&mut buf).unwrap_or(0);
                    let request = String::from_utf8_lossy(&buf[..n]).into_owned();
                    let path = request
                        .split_whitespace()
                        .nth(1)
                        .unwrap_or_default()
                        .to_string();
                    seen.lock().unwrap().push(path.clone());
                    let (status, body) = routes
                        .iter()
                        .find(|(p, _, _)| *p == path)
                        .map_or((404, Vec::new()), |(_, s, b)| (*s, b.clone()));
                    let _ = write!(
                        stream,
                        "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    );
                    let _ = stream.write_all(&body);
                });
            }
        });
        Server { base, hits }
    }

    /// A server with the usual routes for a release `version` whose package is `tarball`.
    fn release(version: &str, tarball: &[u8], sha: &str) -> Server {
        let name = format!("sentinel-{version}-x86_64-linux.tar.gz");
        let sums = format!("{sha}  {name}\n").into_bytes();
        Server::start(vec![
            ("/latest/download/SHA256SUMS".into(), 200, sums.clone()),
            (format!("/download/{version}/SHA256SUMS"), 200, sums),
            (format!("/download/{version}/{name}"), 200, tarball.to_vec()),
        ])
    }

    fn hits(&self) -> Vec<String> {
        self.hits.lock().unwrap().clone()
    }

    fn tarball_hits(&self) -> usize {
        self.hits()
            .iter()
            .filter(|p| p.ends_with(".tar.gz"))
            .count()
    }
}

/// A `sums` line for a release whose package is irrelevant (the flow stops before it).
fn sums_only(version: &str) -> Server {
    Server::release(version, b"unused", &"0".repeat(64))
}

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sentinel-update-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A home with `~/.local/bin/sentinel` already there, as after an install.
fn home(tag: &str) -> Paths {
    let dir = scratch(tag);
    let bin = dir.join(".local/bin");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::write(bin.join("sentinel"), "old-sentinel").unwrap();
    std::fs::write(bin.join("sentinel-widget"), "old-widget").unwrap();
    Paths::from_vars(dir.to_str(), None, None)
}

/// Every file and directory under `root` with its content, to prove nothing changed.
fn tree(root: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(dir: &Path, root: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            let name = path.strip_prefix(root).unwrap().display().to_string();
            if path.is_dir() {
                out.insert(format!("{name}/"), Vec::new());
                walk(&path, root, out);
            } else {
                out.insert(name, std::fs::read(&path).unwrap());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out);
    out
}

fn env(base: &str, installed: Version) -> Env {
    Env {
        base: base.to_string(),
        insecure_http: true,
        installed,
        platform: ("linux".into(), "x86_64".into()),
        timeouts: Timeouts {
            connect: Duration::from_millis(500),
            read: Duration::from_millis(300),
        },
    }
}

/// The machine of the test: records what the update asks of it.
#[derive(Default)]
struct FakeSystem {
    systemctl: Mutex<Vec<Vec<String>>>,
    stops: Mutex<Vec<&'static str>>,
}

impl System for FakeSystem {
    fn claude_version(&self) -> Option<String> {
        None
    }
    fn systemctl(&self, args: &[&str]) -> Result<(), String> {
        self.systemctl
            .lock()
            .unwrap()
            .push(args.iter().map(|a| a.to_string()).collect());
        Ok(())
    }
    fn daemon_active(&self) -> bool {
        false
    }
    fn daemon_enabled(&self) -> bool {
        false
    }
    fn path_var(&self) -> Option<OsString> {
        None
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
    fn stop_widget(&self, _path: &Path, which: Stop) -> Result<(), String> {
        self.stops.lock().unwrap().push(match which {
            Stop::Installed => "installed",
            Stop::Any => "any",
        });
        Ok(())
    }
    fn start_widget(&self, _path: &Path) -> Result<(), String> {
        Ok(())
    }
}

struct Outcome {
    code: i32,
    out: String,
    err: String,
}

fn update(opts: Options, env: &Env, paths: &Paths) -> Outcome {
    update_with(
        opts,
        env,
        paths,
        &FakeSystem::default(),
        &AtomicBool::new(false),
    )
}

fn update_with(
    opts: Options,
    env: &Env,
    paths: &Paths,
    sys: &FakeSystem,
    interrupted: &AtomicBool,
) -> Outcome {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run(&opts, env, paths, sys, interrupted, &mut out, &mut err);
    Outcome {
        code,
        out: String::from_utf8(out).unwrap(),
        err: String::from_utf8(err).unwrap(),
    }
}

fn check() -> Options {
    Options {
        check: true,
        version: None,
    }
}

fn pinned(version: &str) -> Options {
    Options {
        check: false,
        version: Some(version.to_string()),
    }
}

const V030: Version = Version(0, 3, 0);
const V040: Version = Version(0, 4, 0);

// ---------------------------------------------------------------- T5: resolve and compare

#[test]
fn update_latest_equal_says_ja_esta_and_downloads_no_tarball() {
    let server = sums_only("v0.4.0");
    let paths = home("equal");
    let out = update(Options::default(), &env(&server.base, V040), &paths);
    assert_eq!(
        (out.code, out.out.as_str()),
        (0, "Já está na versão v0.4.0.\n"),
        "{}",
        out.err
    );
    assert_eq!(server.tarball_hits(), 0);
    assert_eq!(server.hits(), ["/latest/download/SHA256SUMS"]);
}

#[test]
fn update_installed_newer_than_latest_does_nothing() {
    let server = sums_only("v0.4.0");
    let paths = home("newer");
    let before = tree(&paths.home);
    let out = update(
        Options::default(),
        &env(&server.base, Version(0, 5, 0)),
        &paths,
    );
    assert_eq!(out.code, 0, "{}", out.err);
    assert_eq!(
        out.out,
        "A versão instalada (v0.5.0) é mais nova que a última publicada (v0.4.0); nada a fazer. Use --version para trocar.\n"
    );
    assert_eq!(server.tarball_hits(), 0);
    assert_eq!(tree(&paths.home), before);
}

#[test]
fn update_version_equal_says_ja_esta() {
    let server = sums_only("v0.3.0");
    let paths = home("pinned-equal");
    let before = tree(&paths.home);
    for asked in ["v0.3.0", "0.3.0"] {
        let out = update(pinned(asked), &env(&server.base, V030), &paths);
        assert_eq!(
            (out.code, out.out.as_str()),
            (0, "Já está na versão v0.3.0.\n"),
            "{}",
            out.err
        );
    }
    assert_eq!(server.tarball_hits(), 0);
    assert!(server
        .hits()
        .iter()
        .all(|p| p == "/download/v0.3.0/SHA256SUMS"));
    assert_eq!(tree(&paths.home), before);
}

#[test]
fn update_invalid_version_exits_1_without_connecting() {
    let server = sums_only("v0.4.0");
    for bad in ["1.2", "latest", "v1.2.x", "v1.2.3.4"] {
        let out = update(pinned(bad), &env(&server.base, V030), &home("invalid"));
        assert_eq!(out.code, 1, "{bad}");
        assert_eq!(
            out.err, "sentinel update: versão inválida: use vX.Y.Z\n",
            "{bad}"
        );
        assert!(out.out.is_empty());
    }
    assert!(server.hits().is_empty());
}

#[test]
fn update_missing_version_404_says_does_not_exist() {
    let server = sums_only("v0.4.0");
    let out = update(pinned("v9.9.9"), &env(&server.base, V030), &home("missing"));
    assert_eq!(out.code, 1);
    assert_eq!(
        out.err,
        "sentinel update: a versão v9.9.9 não existe nas releases\n"
    );
}

#[test]
fn check_newer_prints_ha_versao_nova() {
    let server = sums_only("v0.4.0");
    let out = update(check(), &env(&server.base, V030), &home("check-newer"));
    assert_eq!(out.code, 0, "{}", out.err);
    assert_eq!(
        out.out,
        "Há versão nova: v0.4.0 (instalada: v0.3.0). Rode: sentinel update\n"
    );
}

#[test]
fn check_equal_prints_mais_recente() {
    let server = sums_only("v0.4.0");
    let out = update(check(), &env(&server.base, V040), &home("check-equal"));
    assert_eq!(out.code, 0, "{}", out.err);
    assert_eq!(out.out, "Já está na versão v0.4.0, a mais recente.\n");
}

#[test]
fn check_installed_newer_prints_note() {
    let server = sums_only("v0.4.0");
    let out = update(
        check(),
        &env(&server.base, Version(0, 5, 0)),
        &home("check-newer-inst"),
    );
    assert_eq!(out.code, 0, "{}", out.err);
    assert_eq!(
        out.out,
        "A versão instalada (v0.5.0) é mais nova que a última publicada (v0.4.0).\n"
    );
}

#[test]
fn check_downloads_only_sha256sums_and_writes_nothing() {
    let server = sums_only("v0.4.0");
    let paths = home("check-writes");
    let before = tree(&paths.home);
    let out = update(check(), &env(&server.base, V030), &paths);
    assert_eq!(out.code, 0, "{}", out.err);
    assert_eq!(server.hits(), ["/latest/download/SHA256SUMS"]);
    assert_eq!(tree(&paths.home), before);
    assert!(!paths.state_dir.join("update.lock").exists());
}

#[test]
fn check_leaves_home_tree_identical() {
    // `--check` and "Já está" both leave the home, the state folder and the lock untouched.
    let server = sums_only("v0.4.0");
    let paths = home("identical");
    let before = tree(&paths.home);
    for (opts, installed) in [(check(), V030), (check(), V040), (Options::default(), V040)] {
        let out = update(opts, &env(&server.base, installed), &paths);
        assert_eq!(out.code, 0, "{}", out.err);
        assert_eq!(tree(&paths.home), before);
    }
    assert!(!paths.state_dir.exists());
}

#[test]
fn check_without_network_exits_1() {
    let closed = {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        format!("http://{}", l.local_addr().unwrap())
    };
    let out = update(check(), &env(&closed, V030), &home("check-down"));
    assert_eq!(out.code, 1);
    assert!(
        out.err.starts_with("sentinel update: sem rede: "),
        "{}",
        out.err
    );
    assert!(out.out.is_empty());
}

#[test]
fn update_no_connection_says_sem_rede() {
    let closed = {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        format!("http://{}", l.local_addr().unwrap())
    };
    let paths = home("down");
    let before = tree(&paths.home);
    let out = update(Options::default(), &env(&closed, V030), &paths);
    assert_eq!(out.code, 1);
    assert!(
        out.err
            .starts_with(&format!("sentinel update: sem rede: não foi possível baixar {closed}/latest/download/SHA256SUMS")),
        "{}",
        out.err
    );
    assert_eq!(tree(&paths.home), before);
}

#[test]
fn update_other_http_status_is_reported() {
    for status in [403u16, 429, 503] {
        let server = Server::start(vec![(
            "/latest/download/SHA256SUMS".into(),
            status,
            Vec::new(),
        )]);
        let out = update(
            Options::default(),
            &env(&server.base, V030),
            &home("status"),
        );
        assert_eq!(out.code, 1);
        assert_eq!(
            out.err,
            format!(
                "sentinel update: o servidor respondeu {status} para {}/latest/download/SHA256SUMS\n",
                server.base
            )
        );
    }
}

#[test]
fn update_sums_without_the_package_line_is_an_error() {
    let hash = "0".repeat(64);
    for sums in [
        format!("{hash}  outro-arquivo.tar.gz\n"),
        format!("{}  {TARBALL}\n", &hash[..63]),
        String::new(),
    ] {
        let server = Server::start(vec![(
            "/latest/download/SHA256SUMS".into(),
            200,
            sums.into_bytes(),
        )]);
        let out = update(
            Options::default(),
            &env(&server.base, V030),
            &home("nosums"),
        );
        assert_eq!(out.code, 1);
        assert_eq!(
            out.err,
            format!(
                "sentinel update: SHA256SUMS não tem a linha do pacote x86_64: {}/latest/download/SHA256SUMS\n",
                server.base
            )
        );
    }
}

#[test]
fn update_refuses_http_without_insecure_flag() {
    let server = sums_only("v0.4.0");
    let mut strict = env(&server.base, V030);
    strict.insecure_http = false;
    let out = update(Options::default(), &strict, &home("http"));
    assert_eq!(
        (out.code, out.err.as_str()),
        (1, "sentinel update: só https\n")
    );
    assert!(server.hits().is_empty());
}

#[test]
fn update_unsupported_platform_exits_1_without_connecting() {
    let server = sums_only("v0.4.0");
    for (os, arch) in [("macos", "aarch64"), ("linux", "aarch64")] {
        let mut odd = env(&server.base, V030);
        odd.platform = (os.into(), arch.into());
        let out = update(Options::default(), &odd, &home("platform"));
        assert_eq!(out.code, 1);
        assert_eq!(
            out.err,
            format!("sentinel update: sistema não suportado: {os} {arch}. Há pacote só para Linux x86_64.\n")
        );
    }
    assert!(server.hits().is_empty());
}
