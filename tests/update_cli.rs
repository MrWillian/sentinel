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
    static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    Env {
        tmp_dir: scratch(&format!("tmp-{n}")),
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

/// The machine of the test: what runs is a file or a flag, and every request is recorded in
/// order. The widget "runs" while `widget.running` exists in the home.
struct FakeSystem {
    active: bool,
    enabled: bool,
    widget_flag: PathBuf,
    calls: Mutex<Vec<String>>,
}

impl FakeSystem {
    fn new(paths: &Paths) -> FakeSystem {
        FakeSystem {
            active: false,
            enabled: true,
            widget_flag: paths.home.join("widget.running"),
            calls: Mutex::new(Vec::new()),
        }
    }

    fn state(mut self, active: bool, enabled: bool) -> FakeSystem {
        (self.active, self.enabled) = (active, enabled);
        self
    }

    fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }
}

impl System for FakeSystem {
    fn claude_version(&self) -> Option<String> {
        None
    }
    fn systemctl(&self, args: &[&str]) -> Result<(), String> {
        self.calls
            .lock()
            .unwrap()
            .push(format!("systemctl {}", args.join(" ")));
        Ok(())
    }
    fn daemon_active(&self) -> bool {
        self.active
    }
    fn daemon_enabled(&self) -> bool {
        self.enabled
    }
    fn update_icon_cache(&self, _theme_dir: &Path) -> Result<(), String> {
        Ok(())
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
        self.widget_flag.exists()
    }
    fn stop_widget(&self, _path: &Path, which: Stop) -> Result<(), String> {
        self.calls.lock().unwrap().push(format!(
            "stop_widget {}",
            match which {
                Stop::Installed => "installed",
                Stop::Any => "any",
            }
        ));
        let _ = std::fs::remove_file(&self.widget_flag);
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
        &FakeSystem::new(paths),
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
    let paths = home("installed-newer");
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

/// A base URL that refuses every connection for as long as the socket is held. It is bound and
/// never listens, so no other listener of this run can be given its port, unlike the port of a
/// listener that was already dropped.
fn refusing_base() -> (String, tokio::net::TcpSocket) {
    let socket = tokio::net::TcpSocket::new_v4().unwrap();
    socket.bind("127.0.0.1:0".parse().unwrap()).unwrap();
    let base = format!("http://{}", socket.local_addr().unwrap());
    (base, socket)
}

#[test]
fn check_without_network_exits_1() {
    let (closed, _held) = refusing_base();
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
    let (closed, _held) = refusing_base();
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

// ---------------------------------------------------------------- T6: download, verify, install

/// How the fake `sentinel install` of a test package behaves.
#[derive(Clone, Copy, PartialEq)]
enum Install {
    /// Copies the package's binaries into `~/.local/bin`.
    Copies,
    /// Exits 1 before touching anything.
    Fails,
    /// Writes one of the binaries, then exits 1.
    FailsAfterCopy,
    /// Copies, and "opens the widget".
    OpensWidget,
    /// Leaves a marker, sleeps, then copies.
    Slow,
}

/// A package whose `sentinel` is a shell script: `--version` prints `shown`, `install` logs to
/// `log` and does what `how` says. Nothing in it touches `$HOME` or systemd.
fn package(shown: &str, paths: &Paths, log: &Path, how: Install) -> (Vec<u8>, String) {
    let bin = paths.bin_file().parent().unwrap().display().to_string();
    let widget = paths.home.join("widget.running").display().to_string();
    let marker = log.with_extension("started").display().to_string();
    let log = log.display().to_string();
    let copy = format!(
        "cp \"$0\" \"{bin}/sentinel\"; cp \"$(dirname \"$0\")/sentinel-widget\" \"{bin}/sentinel-widget\""
    );
    let action = match how {
        Install::Copies => copy,
        Install::Fails => "exit 1".to_string(),
        Install::FailsAfterCopy => format!("cp \"$0\" \"{bin}/sentinel\"; exit 1"),
        Install::OpensWidget => format!("{copy}; touch \"{widget}\""),
        Install::Slow => format!("touch \"{marker}\"; sleep 1; {copy}"),
    };
    let script = format!(
        "#!/bin/sh\ncase \"$1\" in\n--version) echo \"sentinel {shown}\" ;;\ninstall)\n  echo \"install\" >> \"{log}\"\n  if read -r _line; then echo stdin-open >> \"{log}\"; else echo stdin-closed >> \"{log}\"; fi\n  echo \"pgid $(cut -d' ' -f5 /proc/$$/stat)\" >> \"{log}\"\n  echo \"mode $(stat -c %a \"$(dirname \"$(dirname \"$0\")\")\")\" >> \"{log}\"\n  {action}\n  ;;\nesac\n"
    );
    let mut builder = tar::Builder::new(flate2::write::GzEncoder::new(
        Vec::new(),
        flate2::Compression::fast(),
    ));
    for (name, body) in [
        ("sentinel", script.as_str()),
        ("sentinel-widget", "#!/bin/sh\n"),
    ] {
        let mut header = tar::Header::new_gnu();
        header.set_size(body.len() as u64);
        header.set_mode(0o755);
        builder
            .append_data(&mut header, name, body.as_bytes())
            .unwrap();
    }
    let bytes = builder.into_inner().unwrap().finish().unwrap();
    let sha = hex::encode(sha2::Sha256::digest(&bytes));
    (bytes, sha)
}

use sha2::Digest;

struct Fixture {
    paths: Paths,
    log: PathBuf,
    server: Server,
    env: Env,
}

/// A home at `installed`, and a server with release `version` whose package behaves as `how`.
fn fixture(tag: &str, installed: Version, version: &str, how: Install) -> Fixture {
    let paths = home(tag);
    let log = scratch(&format!("{tag}-log")).join("install.log");
    let (bytes, sha) = package(&version[1..], &paths, &log, how);
    let server = Server::release(version, &bytes, &sha);
    let env = env(&server.base, installed);
    Fixture {
        paths,
        log,
        server,
        env,
    }
}

impl Fixture {
    fn bin(&self, name: &str) -> String {
        std::fs::read_to_string(self.paths.home.join(".local/bin").join(name)).unwrap()
    }

    fn log(&self) -> String {
        std::fs::read_to_string(&self.log).unwrap_or_default()
    }

    fn temp_left(&self) -> Vec<String> {
        std::fs::read_dir(&self.env.tmp_dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect()
    }

    fn with_unit(&self) {
        let unit = sentinel::installer::systemd::unit_file(&self.paths);
        std::fs::create_dir_all(unit.parent().unwrap()).unwrap();
        std::fs::write(unit, "[Unit]\n").unwrap();
    }
}

#[test]
fn update_latest_newer_installs_and_prints_atualizado() {
    let fx = fixture("newer", V030, "v0.4.0", Install::Copies);
    let out = update(Options::default(), &fx.env, &fx.paths);
    assert_eq!(out.code, 0, "{}", out.err);
    assert_eq!(out.out, "Atualizado de v0.3.0 para v0.4.0.\n");
    assert!(fx.bin("sentinel").contains("sentinel 0.4.0"));
    assert_eq!(fx.server.tarball_hits(), 1);
}

#[test]
fn update_installs_by_running_the_package_install() {
    let fx = fixture("runs-install", V030, "v0.4.0", Install::Copies);
    let out = update(Options::default(), &fx.env, &fx.paths);
    assert_eq!(out.code, 0, "{}", out.err);
    assert!(
        fx.log().starts_with("install\nstdin-closed\n"),
        "{}",
        fx.log()
    );
    // The two binaries in `~/.local/bin` are the ones the package's install put there.
    assert!(fx.bin("sentinel").contains("sentinel 0.4.0"));
    assert_eq!(fx.bin("sentinel-widget"), "#!/bin/sh\n");
}

#[test]
fn update_writes_nothing_before_sha_verified() {
    let paths = home("sha-tree");
    let log = scratch("sha-tree-log").join("install.log");
    let (mut bytes, sha) = package("0.4.0", &paths, &log, Install::Copies);
    let last = bytes.len() - 1;
    bytes[last] ^= 0xff;
    let server = Server::release("v0.4.0", &bytes, &sha);
    let before = tree(&paths.home);
    let env = env(&server.base, V030);
    let out = update(Options::default(), &env, &paths);
    assert_eq!(out.code, 1);
    assert_eq!(
        out.err,
        format!("sentinel update: SHA-256 não confere para {TARBALL}; nada foi alterado\n")
    );
    assert_eq!(tree(&paths.home), before);
    assert!(!paths.state_dir.exists());
}

#[test]
fn update_sha_mismatch_refuses_and_never_runs_the_package() {
    let paths = home("sha-never");
    let log = scratch("sha-never-log").join("install.log");
    let (mut bytes, sha) = package("0.4.0", &paths, &log, Install::Copies);
    bytes[10] ^= 0xff;
    let server = Server::release("v0.4.0", &bytes, &sha);
    let env = env(&server.base, V030);
    let out = update(Options::default(), &env, &paths);
    assert_eq!(out.code, 1);
    assert!(out.err.contains("SHA-256 não confere"), "{}", out.err);
    assert!(!log.exists(), "the package ran");
    assert!(std::fs::read_dir(&env.tmp_dir).unwrap().next().is_none());
}

#[test]
fn update_failed_package_install_reports_and_exits_1() {
    let fx = fixture("fails", V030, "v0.4.0", Install::Fails);
    let out = update(Options::default(), &fx.env, &fx.paths);
    assert_eq!(out.code, 1);
    assert_eq!(
        out.err,
        "sentinel update: a instalação de v0.4.0 falhou; a v0.3.0 continua instalada\n"
    );
    assert_eq!(fx.bin("sentinel"), "old-sentinel");
    assert_eq!(fx.bin("sentinel-widget"), "old-widget");
}

#[test]
fn update_unwritable_bin_dir_names_the_path() {
    use std::os::unix::fs::PermissionsExt;
    let fx = fixture("readonly", V030, "v0.4.0", Install::Copies);
    let dir = fx.paths.home.join(".local/bin");
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o500)).unwrap();
    let out = update(Options::default(), &fx.env, &fx.paths);
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(out.code, 1);
    assert_eq!(
        out.err,
        format!(
            "sentinel update: não foi possível gravar {}\n",
            dir.display()
        )
    );
    assert_eq!(fx.bin("sentinel"), "old-sentinel");
    assert!(fx.log().is_empty());
}

fn agent_record(paths: &Paths, cursor_created_file: bool) -> serde_json::Value {
    serde_json::json!({
        "created_settings": false,
        "empty_keys": [],
        "agents": {
            "include": [],
            "skip": [],
            "integrated": {
                "claude": { "file": paths.home.join(".claude/settings.json").display().to_string() },
                "cursor": {
                    "file": paths.home.join(".cursor/hooks.json").display().to_string(),
                    "events": ["beforeSubmitPrompt", "stop"],
                    "created_file": cursor_created_file,
                    "created_events": ["beforeSubmitPrompt", "stop"],
                },
                "opencode": { "file": paths.home.join(".config/opencode/plugins/sentinel.js").display().to_string() },
            }
        }
    })
}

fn write_agent_record(paths: &Paths, cursor_created_file: bool) {
    std::fs::create_dir_all(&paths.state_dir).unwrap();
    std::fs::write(
        paths.state_dir.join("install.json"),
        agent_record(paths, cursor_created_file).to_string(),
    )
    .unwrap();
}

fn sentinel_cursor_command(paths: &Paths) -> String {
    format!("\"{}\" hook --agent cursor", paths.bin_file().display())
}

const ROLLBACK_THIRD_PARTY: &str = r#"{
  "version": 1,
  "hooks": {
    "preToolUse": [{ "command": "rtk hook cursor", "matcher": "Shell" }],
    "beforeSubmitPrompt": [{ "command": "/opt/orca/cursor-hook.sh" }],
    "stop": [{ "command": "rtk hook stop" }]
  }
}"#;

fn write_rollback_agents(paths: &Paths, with_third_party: bool) {
    let hooks_path = paths.home.join(".cursor/hooks.json");
    std::fs::create_dir_all(hooks_path.parent().unwrap()).unwrap();
    let command = sentinel_cursor_command(paths);
    let value = if with_third_party {
        let mut value: serde_json::Value = serde_json::from_str(ROLLBACK_THIRD_PARTY).unwrap();
        for event in ["beforeSubmitPrompt", "stop"] {
            value["hooks"][event]
                .as_array_mut()
                .unwrap()
                .push(serde_json::json!({ "command": command }));
        }
        value
    } else {
        serde_json::json!({
            "version": 1,
            "hooks": {
                "beforeSubmitPrompt": [{ "command": command }],
                "stop": [{ "command": command }]
            }
        })
    };
    std::fs::write(hooks_path, serde_json::to_string_pretty(&value).unwrap()).unwrap();

    let plugins = paths.home.join(".config/opencode/plugins");
    std::fs::create_dir_all(&plugins).unwrap();
    std::fs::write(
        plugins.join("sentinel.js"),
        b"// @sentinel-plugin\n// sentinel\n",
    )
    .unwrap();
    std::fs::write(plugins.join("third-party.js"), b"// third-party\n").unwrap();
}

#[test]
fn update_rollback_removes_cursor_and_opencode_integrations() {
    let fx = fixture(
        "rollback-agents",
        Version(0, 5, 0),
        "v0.4.1",
        Install::Copies,
    );
    write_agent_record(&fx.paths, false);
    write_rollback_agents(&fx.paths, true);
    let out = update(pinned("v0.4.1"), &fx.env, &fx.paths);
    assert_eq!(out.code, 0, "{}", out.err);
    assert_eq!(
        out.out,
        "Revertido de v0.5.0 para v0.4.1.\n\
         Integrações removidas antes do downgrade: Cursor, opencode.\n"
    );
    let third_party: serde_json::Value = serde_json::from_str(ROLLBACK_THIRD_PARTY).unwrap();
    let hooks: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(fx.paths.home.join(".cursor/hooks.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(hooks, third_party);
    let plugins = fx.paths.home.join(".config/opencode/plugins");
    assert!(!plugins.join("sentinel.js").exists());
    assert_eq!(
        std::fs::read(plugins.join("third-party.js")).unwrap(),
        b"// third-party\n"
    );
    assert!(fx.log().starts_with("install\n"));
    assert!(fx.bin("sentinel").contains("sentinel 0.4.1"));
}

#[test]
fn update_rollback_without_our_integrations_prints_no_removed_line() {
    let fx = fixture("rollback-none", Version(0, 5, 0), "v0.4.1", Install::Copies);
    let hooks_path = fx.paths.home.join(".cursor/hooks.json");
    std::fs::create_dir_all(hooks_path.parent().unwrap()).unwrap();
    std::fs::write(&hooks_path, ROLLBACK_THIRD_PARTY).unwrap();
    let plugins = fx.paths.home.join(".config/opencode/plugins");
    std::fs::create_dir_all(&plugins).unwrap();
    std::fs::write(plugins.join("sentinel.js"), b"// not ours\n").unwrap();
    let out = update(pinned("v0.4.1"), &fx.env, &fx.paths);
    assert_eq!(out.code, 0, "{}", out.err);
    assert_eq!(out.out, "Revertido de v0.5.0 para v0.4.1.\n");
    assert_eq!(
        std::fs::read_to_string(&hooks_path).unwrap(),
        ROLLBACK_THIRD_PARTY
    );
    assert_eq!(
        std::fs::read(plugins.join("sentinel.js")).unwrap(),
        b"// not ours\n"
    );
}

#[test]
fn update_rollback_removes_a_cursor_hooks_file_created_by_sentinel() {
    let fx = fixture(
        "rollback-created",
        Version(0, 5, 0),
        "v0.4.1",
        Install::Copies,
    );
    write_agent_record(&fx.paths, true);
    write_rollback_agents(&fx.paths, false);
    // Keep no third-party plugin: only the marked one exists.
    let plugins = fx.paths.home.join(".config/opencode/plugins");
    std::fs::remove_file(plugins.join("third-party.js")).unwrap();
    let out = update(pinned("v0.4.1"), &fx.env, &fx.paths);
    assert_eq!(out.code, 0, "{}", out.err);
    assert!(
        out.out
            .contains("Integrações removidas antes do downgrade: Cursor, opencode."),
        "{}",
        out.out
    );
    assert!(!fx.paths.home.join(".cursor/hooks.json").exists());
    assert!(!plugins.join("sentinel.js").exists());
}

#[test]
fn update_rollback_cleanup_failure_aborts_before_replacing_the_binary() {
    let fx = fixture("rollback-fail", Version(0, 5, 0), "v0.4.1", Install::Copies);
    write_agent_record(&fx.paths, false);
    let hooks_path = fx.paths.home.join(".cursor/hooks.json");
    std::fs::create_dir_all(hooks_path.parent().unwrap()).unwrap();
    let invalid = b"{ \"version\": 1, \"hooks\": { ";
    std::fs::write(&hooks_path, invalid).unwrap();
    let plugin = fx.paths.home.join(".config/opencode/plugins/sentinel.js");
    std::fs::create_dir_all(plugin.parent().unwrap()).unwrap();
    std::fs::write(&plugin, b"// @sentinel-plugin\n").unwrap();
    let out = update(pinned("v0.4.1"), &fx.env, &fx.paths);
    assert_eq!(out.code, 1);
    assert!(out.err.contains("Cursor"), "{}", out.err);
    assert!(out.err.contains("o binário não foi trocado"), "{}", out.err);
    assert_eq!(fx.bin("sentinel"), "old-sentinel");
    assert!(fx.log().is_empty(), "the old package install ran");
    assert_eq!(std::fs::read(&hooks_path).unwrap(), invalid);
    assert!(plugin.exists());
}

#[test]
fn update_rollback_cleanup_failure_restores_what_it_already_removed() {
    let fx = fixture(
        "rollback-partial",
        Version(0, 5, 0),
        "v0.4.1",
        Install::Copies,
    );
    write_agent_record(&fx.paths, false);
    write_rollback_agents(&fx.paths, true);
    let hooks_path = fx.paths.home.join(".cursor/hooks.json");
    let hooks_before = std::fs::read(&hooks_path).unwrap();
    let plugin = fx.paths.home.join(".config/opencode/plugins/sentinel.js");
    std::fs::remove_file(&plugin).unwrap();
    std::fs::create_dir(&plugin).unwrap();
    let out = update(pinned("v0.4.1"), &fx.env, &fx.paths);
    assert_eq!(out.code, 1);
    assert!(out.err.contains("opencode"), "{}", out.err);
    assert!(out.err.contains("Cursor"), "{}", out.err);
    assert!(
        out.err
            .contains("integrações removidas e restauradas: Cursor"),
        "{}",
        out.err
    );
    assert!(out.err.contains("o binário não foi trocado"), "{}", out.err);
    assert_eq!(fx.bin("sentinel"), "old-sentinel");
    assert!(fx.log().is_empty(), "the old package install ran");
    assert_eq!(std::fs::read(&hooks_path).unwrap(), hooks_before);
    assert!(plugin.is_dir());
    let third_party = fx
        .paths
        .home
        .join(".config/opencode/plugins/third-party.js");
    assert_eq!(std::fs::read(third_party).unwrap(), b"// third-party\n");
}

#[test]
fn update_rollback_install_failure_after_cleanup_restores_everything() {
    for (tag, how) in [
        ("rollback-install-fails", Install::Fails),
        ("rollback-install-fails-copy", Install::FailsAfterCopy),
    ] {
        let fx = fixture(tag, Version(0, 5, 0), "v0.4.1", how);
        write_agent_record(&fx.paths, false);
        write_rollback_agents(&fx.paths, true);
        let hooks_path = fx.paths.home.join(".cursor/hooks.json");
        let hooks_before = std::fs::read(&hooks_path).unwrap();
        let plugin = fx.paths.home.join(".config/opencode/plugins/sentinel.js");
        let plugin_before = std::fs::read(&plugin).unwrap();
        let out = update(pinned("v0.4.1"), &fx.env, &fx.paths);
        assert_eq!(out.code, 1, "{tag}: {}", out.err);
        assert!(
            out.err
                .contains("a instalação de v0.4.1 falhou; a v0.5.0 continua instalada"),
            "{tag}: {}",
            out.err
        );
        assert!(
            out.err
                .contains("integrações removidas e restauradas: Cursor, opencode"),
            "{tag}: {}",
            out.err
        );
        assert_eq!(fx.bin("sentinel"), "old-sentinel", "{tag}");
        assert_eq!(fx.bin("sentinel-widget"), "old-widget", "{tag}");
        assert!(fx.log().starts_with("install\n"), "{tag}");
        assert_eq!(std::fs::read(&hooks_path).unwrap(), hooks_before, "{tag}");
        assert_eq!(std::fs::read(plugin).unwrap(), plugin_before, "{tag}");
    }
}

#[test]
fn update_rollback_failures_before_cleanup_keep_integrations_and_binary_intact() {
    let assert_intact = |paths: &Paths, hooks_before: &[u8], plugin_before: &[u8]| {
        assert_eq!(
            std::fs::read(paths.home.join(".cursor/hooks.json")).unwrap(),
            hooks_before
        );
        assert_eq!(
            std::fs::read(paths.home.join(".config/opencode/plugins/sentinel.js")).unwrap(),
            plugin_before
        );
        assert_eq!(
            std::fs::read_to_string(paths.bin_file()).unwrap(),
            "old-sentinel"
        );
    };

    // Download failure.
    let paths = home("rollback-download");
    write_agent_record(&paths, false);
    write_rollback_agents(&paths, true);
    let hooks_before = std::fs::read(paths.home.join(".cursor/hooks.json")).unwrap();
    let plugin_before =
        std::fs::read(paths.home.join(".config/opencode/plugins/sentinel.js")).unwrap();
    let closed = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", closed.local_addr().unwrap());
    drop(closed);
    let out = update(pinned("v0.4.1"), &env(&base, Version(0, 5, 0)), &paths);
    assert_eq!(out.code, 1);
    assert_intact(&paths, &hooks_before, &plugin_before);

    // Checksum failure.
    let paths = home("rollback-checksum");
    write_agent_record(&paths, false);
    write_rollback_agents(&paths, true);
    let hooks_before = std::fs::read(paths.home.join(".cursor/hooks.json")).unwrap();
    let plugin_before =
        std::fs::read(paths.home.join(".config/opencode/plugins/sentinel.js")).unwrap();
    let log = scratch("rollback-sha-log").join("install.log");
    let (mut bytes, sha) = package("0.4.1", &paths, &log, Install::Copies);
    let last = bytes.len() - 1;
    bytes[last] ^= 0xff;
    let server = Server::release("v0.4.1", &bytes, &sha);
    let out = update(
        pinned("v0.4.1"),
        &env(&server.base, Version(0, 5, 0)),
        &paths,
    );
    assert_eq!(out.code, 1);
    assert!(out.err.contains("SHA-256 não confere"), "{}", out.err);
    assert_intact(&paths, &hooks_before, &plugin_before);
    assert!(!log.exists());

    // Package version mismatch.
    let paths = home("rollback-version");
    write_agent_record(&paths, false);
    write_rollback_agents(&paths, true);
    let hooks_before = std::fs::read(paths.home.join(".cursor/hooks.json")).unwrap();
    let plugin_before =
        std::fs::read(paths.home.join(".config/opencode/plugins/sentinel.js")).unwrap();
    let log = scratch("rollback-version-log").join("install.log");
    let (bytes, sha) = package("9.9.9", &paths, &log, Install::Copies);
    let server = Server::release("v0.4.1", &bytes, &sha);
    let out = update(
        pinned("v0.4.1"),
        &env(&server.base, Version(0, 5, 0)),
        &paths,
    );
    assert_eq!(out.code, 1);
    assert!(
        out.err.contains("o pacote não é da versão v0.4.1"),
        "{}",
        out.err
    );
    assert_intact(&paths, &hooks_before, &plugin_before);
    assert!(!log.exists());
}

fn package_with_script(_paths: &Paths, script: &str) -> (Vec<u8>, String) {
    let mut builder = tar::Builder::new(flate2::write::GzEncoder::new(
        Vec::new(),
        flate2::Compression::fast(),
    ));
    for (name, body) in [("sentinel", script), ("sentinel-widget", "#!/bin/sh\n")] {
        let mut header = tar::Header::new_gnu();
        header.set_size(body.len() as u64);
        header.set_mode(0o755);
        builder
            .append_data(&mut header, name, body.as_bytes())
            .unwrap();
    }
    let bytes = builder.into_inner().unwrap().finish().unwrap();
    let sha = hex::encode(sha2::Sha256::digest(&bytes));
    (bytes, sha)
}

fn make_executable(path: &Path, body: &[u8]) {
    std::fs::write(path, body).unwrap();
    let mut perms = std::fs::metadata(path).unwrap().permissions();
    std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o755);
    std::fs::set_permissions(path, perms).unwrap();
}

#[test]
fn update_rollback_with_real_binary_restores_state_and_verifies_version() {
    let fx = fixture(
        "rollback-real",
        Version(0, 5, 0),
        "v0.4.1",
        Install::FailsAfterCopy,
    );
    let real = std::fs::read(env!("CARGO_BIN_EXE_sentinel")).unwrap();
    make_executable(&fx.paths.bin_file(), &real);
    write_agent_record(&fx.paths, false);
    write_rollback_agents(&fx.paths, true);
    let hooks_before = std::fs::read(fx.paths.home.join(".cursor/hooks.json")).unwrap();
    let plugin_before =
        std::fs::read(fx.paths.home.join(".config/opencode/plugins/sentinel.js")).unwrap();
    let sys = FakeSystem::new(&fx.paths).state(true, true);
    let out = update_with(
        pinned("v0.4.1"),
        &fx.env,
        &fx.paths,
        &sys,
        &AtomicBool::new(false),
    );
    assert_eq!(out.code, 1, "{}", out.err);
    assert_eq!(std::fs::read(fx.paths.bin_file()).unwrap(), real);
    assert_eq!(fx.bin("sentinel-widget"), "old-widget");
    assert_eq!(
        std::fs::read(fx.paths.home.join(".cursor/hooks.json")).unwrap(),
        hooks_before
    );
    assert_eq!(
        std::fs::read(fx.paths.home.join(".config/opencode/plugins/sentinel.js")).unwrap(),
        plugin_before
    );
    assert!(out.err.contains("restauração concluída"), "{}", out.err);
    // The restored binary is the real one, so it reports the version of this package.
    let restored = env!("CARGO_PKG_VERSION");
    assert!(
        out.err
            .contains(&format!("estado verificado: ficou a v{restored}")),
        "{}",
        out.err
    );
    assert!(
        out.err
            .contains("com os hooks do Cursor da 0.5.0 e o plugin do opencode"),
        "{}",
        out.err
    );
    assert!(
        out.err
            .contains(&format!("widget: v{restored} (restaurado: não precisou)")),
        "{}",
        out.err
    );
    assert!(
        !out.err.contains("rode sentinel update para recuperar"),
        "{}",
        out.err
    );
    assert_eq!(
        sys.calls(),
        [
            "systemctl stop sentinel.service",
            "stop_widget installed",
            "systemctl restart sentinel.service"
        ]
    );
}

#[test]
fn update_rollback_binary_restore_failure_leaves_integrations_removed() {
    let paths = home("rollback-binary-restore-fails");
    write_agent_record(&paths, false);
    write_rollback_agents(&paths, true);
    make_executable(
        &paths.bin_file(),
        b"#!/bin/sh\ncase \"$1\" in --version) echo 'sentinel 0.5.0' ;; esac\n",
    );
    let log = scratch("rollback-binary-restore-log").join("install.log");
    let bin = paths.bin_file().parent().unwrap().display().to_string();
    let script = format!(
        "#!/bin/sh\ncase \"$1\" in\n--version) echo \"sentinel 0.4.1\" ;;\ninstall)\n  echo install >> \"{}\"\n  cp \"$0\" \"{bin}/sentinel\"\n  chmod 555 \"{bin}\"\n  exit 1\n  ;;\nesac\n",
        log.display()
    );
    let (bytes, sha) = package_with_script(&paths, &script);
    let server = Server::release("v0.4.1", &bytes, &sha);
    let out = update(
        pinned("v0.4.1"),
        &env(&server.base, Version(0, 5, 0)),
        &paths,
    );
    use std::os::unix::fs::PermissionsExt;
    let mut perms = std::fs::metadata(paths.bin_file().parent().unwrap())
        .unwrap()
        .permissions();
    perms.set_mode(0o755);
    std::fs::set_permissions(paths.bin_file().parent().unwrap(), perms).unwrap();
    assert_eq!(out.code, 1, "{}", out.err);
    assert!(
        out.err.contains("não foi possível restaurar os binários"),
        "{}",
        out.err
    );
    assert!(
        out.err
            .contains("as integrações Cursor, opencode ficaram removidas"),
        "{}",
        out.err
    );
    assert!(
        out.err.contains("estado verificado: ficou a v0.4.1"),
        "{}",
        out.err
    );
    assert!(out.err.contains("sem os hooks do Cursor"), "{}", out.err);
    assert!(out.err.contains("aviso: os binários em "), "{}", out.err);
    assert!(
        out.err.contains("mudaram durante a instalação que falhou"),
        "{}",
        out.err
    );
    assert!(
        out.err
            .contains("widget: v0.5.0 (restaurado: não precisou)"),
        "{}",
        out.err
    );
    let recovery = "wget -qO- https://raw.githubusercontent.com/MrWillian/sentinel/main/install-release.sh | SENTINEL_VERSION=v0.4.1 sh";
    assert!(
        out.err
            .contains(&format!("para recuperar rode: {recovery}")),
        "{}",
        out.err
    );
    assert!(
        out.err
            .contains("aviso: esse comando conclui o downgrade para v0.4.1"),
        "{}",
        out.err
    );
    let third_party: serde_json::Value = serde_json::from_str(ROLLBACK_THIRD_PARTY).unwrap();
    let hooks: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(paths.home.join(".cursor/hooks.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(hooks, third_party);
    assert!(!paths
        .home
        .join(".config/opencode/plugins/sentinel.js")
        .exists());
    assert_eq!(
        std::fs::read(paths.home.join(".config/opencode/plugins/third-party.js")).unwrap(),
        b"// third-party\n"
    );
    assert!(log.exists());
}

#[test]
fn update_rollback_only_widget_failure_points_to_reinstall_not_update() {
    let paths = home("rollback-widget-only");
    make_executable(
        &paths.bin_file(),
        b"#!/bin/sh\ncase \"$1\" in --version) echo 'sentinel 0.5.0' ;; esac\n",
    );
    let log = scratch("rollback-widget-only-log").join("install.log");
    let bin = paths.bin_file().parent().unwrap().display().to_string();
    let widget = paths
        .bin_file()
        .with_file_name("sentinel-widget")
        .display()
        .to_string();
    let script = format!(
        "#!/bin/sh\ncase \"$1\" in\n--version) echo \"sentinel 0.4.1\" ;;\ninstall)\n  echo install >> \"{}\"\n  cp \"$0\" \"{bin}/sentinel\"\n  cp \"$(dirname \"$0\")/sentinel-widget\" \"{bin}/sentinel-widget\"\n  rm \"{widget}\"\n  mkdir \"{widget}\"\n  exit 1\n  ;;\nesac\n",
        log.display()
    );
    let (bytes, sha) = package_with_script(&paths, &script);
    let server = Server::release("v0.4.1", &bytes, &sha);
    let out = update(
        pinned("v0.4.1"),
        &env(&server.base, Version(0, 5, 0)),
        &paths,
    );
    assert_eq!(out.code, 1, "{}", out.err);
    assert!(
        out.err
            .contains("não foi possível restaurar os binários: sentinel-widget:"),
        "{}",
        out.err
    );
    assert!(
        out.err.contains("estado verificado: ficou a v0.5.0"),
        "{}",
        out.err
    );
    assert!(out.err.contains("sem widget instalado"), "{}", out.err);
    assert!(!out.err.contains("widget: v"), "{}", out.err);
    assert!(!out.err.contains("rode sentinel update"), "{}", out.err);
    let recovery = "wget -qO- https://raw.githubusercontent.com/MrWillian/sentinel/main/install-release.sh | SENTINEL_VERSION=v0.5.0 sh";
    assert!(
        out.err
            .contains(&format!("para recuperar rode: {recovery}")),
        "{}",
        out.err
    );
    assert!(!out.err.contains("conclui o downgrade"), "{}", out.err);
    assert!(std::fs::read_to_string(paths.bin_file())
        .unwrap()
        .contains("sentinel 0.5.0"));
    assert!(paths.bin_file().with_file_name("sentinel-widget").is_dir());
}

#[test]
fn update_disk_full_reports_widget_version_and_restore_state() {
    let paths = home("disk-full");
    make_executable(
        &paths.bin_file(),
        b"#!/bin/sh\ncase \"$1\" in --version) echo 'sentinel 0.5.0' ;; esac\n",
    );
    let log = scratch("disk-full-log").join("install.log");
    let bin_dir = paths.bin_file().parent().unwrap().to_path_buf();
    let bin = bin_dir.display().to_string();
    let script = format!(
        "#!/bin/sh\ncase \"$1\" in\n--version) echo \"sentinel 0.4.1\" ;;\ninstall)\n  echo install >> \"{}\"\n  cp \"$0\" \"{bin}/sentinel\"\n  cp \"$(dirname \"$0\")/sentinel-widget\" \"{bin}/sentinel-widget\"\n  exit 1\n  ;;\nesac\n",
        log.display()
    );
    let (bytes, sha) = package_with_script(&paths, &script);
    // A directory at every temp path makes the restore write fail with EISDIR,
    // independent of the uid running the test (as a full disk would).
    let pid = std::process::id();
    for seq in 0..256 {
        for name in ["sentinel", "sentinel-widget"] {
            std::fs::create_dir(bin_dir.join(format!(".{name}.sentinel-restore-{pid}-{seq}")))
                .unwrap();
        }
    }
    let server = Server::release("v0.4.1", &bytes, &sha);
    let out = update(
        pinned("v0.4.1"),
        &env(&server.base, Version(0, 5, 0)),
        &paths,
    );
    assert_eq!(out.code, 1, "{}", out.err);
    assert!(
        out.err
            .contains("não foi possível restaurar os binários: sentinel:"),
        "{}",
        out.err
    );
    assert!(
        out.err
            .contains("sentinel-widget: não foi possível restaurar"),
        "{}",
        out.err
    );
    assert!(
        out.err.contains("estado verificado: ficou a v0.4.1"),
        "{}",
        out.err
    );
    assert!(
        out.err.contains("widget: v0.4.1 (restaurado: não)"),
        "{}",
        out.err
    );
    assert!(out.err.contains("aviso: os binários em "), "{}", out.err);
    assert!(
        out.err.contains("mudaram durante a instalação que falhou"),
        "{}",
        out.err
    );
    let recovery = "wget -qO- https://raw.githubusercontent.com/MrWillian/sentinel/main/install-release.sh | SENTINEL_VERSION=v0.4.1 sh";
    assert!(
        out.err
            .contains(&format!("para recuperar rode: {recovery}")),
        "{}",
        out.err
    );
    assert!(
        out.err
            .contains("aviso: esse comando conclui o downgrade para v0.4.1"),
        "{}",
        out.err
    );
}

#[test]
fn update_upgrade_restore_failure_does_not_warn_downgrade() {
    let paths = home("upgrade-restore-failure");
    make_executable(
        &paths.bin_file(),
        b"#!/bin/sh\ncase \"$1\" in --version) echo 'sentinel 0.4.0' ;; esac\n",
    );
    let log = scratch("upgrade-restore-failure-log").join("install.log");
    let bin_dir = paths.bin_file().parent().unwrap().to_path_buf();
    let bin = bin_dir.display().to_string();
    let script = format!(
        "#!/bin/sh\ncase \"$1\" in\n--version) echo \"sentinel 0.4.1\" ;;\ninstall)\n  echo install >> \"{}\"\n  cp \"$0\" \"{bin}/.new-sentinel\"\n  mv -f \"{bin}/.new-sentinel\" \"{bin}/sentinel\"\n  exit 1\n  ;;\nesac\n",
        log.display()
    );
    let (bytes, sha) = package_with_script(&paths, &script);
    // The binary remains at the target version, so the recovery is pinned to it;
    // only the upgrade direction keeps the downgrade warning out.
    let pid = std::process::id();
    for seq in 0..256 {
        std::fs::create_dir(bin_dir.join(format!(".sentinel.sentinel-restore-{pid}-{seq}")))
            .unwrap();
    }
    let server = Server::release("v0.4.1", &bytes, &sha);
    let out = update(
        pinned("v0.4.1"),
        &env(&server.base, Version(0, 4, 0)),
        &paths,
    );
    assert_eq!(out.code, 1, "{}", out.err);
    assert!(
        out.err
            .contains("não foi possível restaurar os binários: sentinel:"),
        "{}",
        out.err
    );
    assert!(
        out.err.contains("estado verificado: ficou a v0.4.1"),
        "{}",
        out.err
    );
    let recovery = "wget -qO- https://raw.githubusercontent.com/MrWillian/sentinel/main/install-release.sh | SENTINEL_VERSION=v0.4.1 sh";
    assert!(
        out.err
            .contains(&format!("para recuperar rode: {recovery}")),
        "{}",
        out.err
    );
    assert!(!out.err.contains("conclui o downgrade"), "{}", out.err);
}

#[test]
fn update_rollback_restores_binaries_that_were_symlinks() {
    let paths = home("rollback-symlink");
    let targets = paths.home.join("opt");
    std::fs::create_dir_all(&targets).unwrap();
    let real_sentinel = targets.join("sentinel-real");
    let real_widget = targets.join("sentinel-widget-real");
    make_executable(
        &real_sentinel,
        b"#!/bin/sh\ncase \"$1\" in --version) echo 'sentinel 0.5.0' ;; esac\n",
    );
    std::fs::write(&real_widget, b"target-widget").unwrap();
    let sentinel_link = paths.bin_file();
    let widget_link = sentinel_link.with_file_name("sentinel-widget");
    std::fs::remove_file(&sentinel_link).unwrap();
    std::fs::remove_file(&widget_link).unwrap();
    let sentinel_target = PathBuf::from("../../opt/sentinel-real");
    std::os::unix::fs::symlink(&sentinel_target, &sentinel_link).unwrap();
    std::os::unix::fs::symlink(&real_widget, &widget_link).unwrap();

    let log = scratch("rollback-symlink-log").join("install.log");
    let bin = sentinel_link.parent().unwrap().display().to_string();
    // Replaces each path by rename, as the real v0.4.1 package does.
    let script = format!(
        "#!/bin/sh\ncase \"$1\" in\n--version) echo \"sentinel 0.4.1\" ;;\ninstall)\n  echo install >> \"{}\"\n  cp \"$0\" \"{bin}/.new-sentinel\"\n  mv -f \"{bin}/.new-sentinel\" \"{bin}/sentinel\"\n  cp \"$(dirname \"$0\")/sentinel-widget\" \"{bin}/.new-widget\"\n  mv -f \"{bin}/.new-widget\" \"{bin}/sentinel-widget\"\n  exit 1\n  ;;\nesac\n",
        log.display()
    );
    let (bytes, sha) = package_with_script(&paths, &script);
    let server = Server::release("v0.4.1", &bytes, &sha);
    let out = update(
        pinned("v0.4.1"),
        &env(&server.base, Version(0, 5, 0)),
        &paths,
    );
    assert_eq!(out.code, 1, "{}", out.err);
    assert!(out.err.contains("restauração concluída"), "{}", out.err);
    assert!(
        out.err.contains("estado verificado: ficou a v0.5.0"),
        "{}",
        out.err
    );
    for (path, target) in [
        (&sentinel_link, &sentinel_target),
        (&widget_link, &real_widget),
    ] {
        let meta = std::fs::symlink_metadata(path).unwrap();
        assert!(
            meta.file_type().is_symlink(),
            "{} virou arquivo comum",
            path.display()
        );
        assert_eq!(std::fs::read_link(path).unwrap(), *target);
    }
    assert_eq!(
        std::fs::read(&real_sentinel).unwrap(),
        b"#!/bin/sh\ncase \"$1\" in --version) echo 'sentinel 0.5.0' ;; esac\n"
    );
    assert_eq!(std::fs::read(&real_widget).unwrap(), b"target-widget");
    let leftovers: Vec<_> = std::fs::read_dir(sentinel_link.parent().unwrap())
        .unwrap()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.contains("sentinel-restore"))
        .collect();
    assert!(leftovers.is_empty(), "leftover temps: {leftovers:?}");
}

#[test]
fn update_rollback_without_widget_says_there_is_no_widget() {
    for (tag, copies_widget) in [("no-widget-created", true), ("no-widget-untouched", false)] {
        let paths = home(tag);
        make_executable(
            &paths.bin_file(),
            b"#!/bin/sh\ncase \"$1\" in --version) echo 'sentinel 0.5.0' ;; esac\n",
        );
        std::fs::remove_file(paths.bin_file().with_file_name("sentinel-widget")).unwrap();
        let log = scratch(&format!("{tag}-log")).join("install.log");
        let bin = paths.bin_file().parent().unwrap().display().to_string();
        let copy_widget = if copies_widget {
            format!("  cp \"$(dirname \"$0\")/sentinel-widget\" \"{bin}/sentinel-widget\"\n")
        } else {
            String::new()
        };
        let script = format!(
            "#!/bin/sh\ncase \"$1\" in\n--version) echo \"sentinel 0.4.1\" ;;\ninstall)\n  echo install >> \"{}\"\n  cp \"$0\" \"{bin}/sentinel\"\n{copy_widget}  exit 1\n  ;;\nesac\n",
            log.display()
        );
        let (bytes, sha) = package_with_script(&paths, &script);
        let server = Server::release("v0.4.1", &bytes, &sha);
        let out = update(
            pinned("v0.4.1"),
            &env(&server.base, Version(0, 5, 0)),
            &paths,
        );
        assert_eq!(out.code, 1, "{tag}: {}", out.err);
        assert!(
            out.err.contains("estado verificado: ficou a v0.5.0"),
            "{tag}: {}",
            out.err
        );
        assert!(
            out.err.contains("sem widget instalado"),
            "{tag}: {}",
            out.err
        );
        assert!(!out.err.contains("widget: v"), "{tag}: {}", out.err);
        assert!(
            !out.err.contains("restaurado: sim") && !out.err.contains("não precisou"),
            "{tag}: {}",
            out.err
        );
        assert!(
            !paths.bin_file().with_file_name("sentinel-widget").exists(),
            "{tag}"
        );
    }
}

#[test]
fn update_rollback_without_widget_and_no_changes_says_no_widget() {
    let paths = home("no-widget-no-changes");
    make_executable(
        &paths.bin_file(),
        b"#!/bin/sh\ncase \"$1\" in --version) echo 'sentinel 0.5.0' ;; esac\n",
    );
    std::fs::remove_file(paths.bin_file().with_file_name("sentinel-widget")).unwrap();
    let log = scratch("no-widget-no-changes-log").join("install.log");
    let script = format!(
        "#!/bin/sh\ncase \"$1\" in\n--version) echo \"sentinel 0.4.1\" ;;\ninstall) echo install >> \"{}\" ; exit 1 ;;\nesac\n",
        log.display()
    );
    let (bytes, sha) = package_with_script(&paths, &script);
    let server = Server::release("v0.4.1", &bytes, &sha);
    let out = update(
        pinned("v0.4.1"),
        &env(&server.base, Version(0, 5, 0)),
        &paths,
    );
    assert_eq!(out.code, 1, "{}", out.err);
    assert!(
        out.err.contains(
            "a instalação de v0.4.1 falhou; a v0.5.0 continua instalada; sem widget instalado"
        ),
        "{}",
        out.err
    );
    assert!(!out.err.contains("widget: v"), "{}", out.err);
}

#[test]
fn update_to_0_5_0_keeps_the_agent_integrations() {
    let fx = fixture(
        "rollback-keeps",
        Version(0, 4, 1),
        "v0.5.0",
        Install::Copies,
    );
    write_agent_record(&fx.paths, false);
    write_rollback_agents(&fx.paths, true);
    let out = update(pinned("v0.5.0"), &fx.env, &fx.paths);
    assert_eq!(out.code, 0, "{}", out.err);
    assert_eq!(out.out, "Atualizado de v0.4.1 para v0.5.0.\n");
    let hooks = std::fs::read_to_string(fx.paths.home.join(".cursor/hooks.json")).unwrap();
    assert!(hooks.contains("--agent cursor"), "{hooks}");
    assert!(fx
        .paths
        .home
        .join(".config/opencode/plugins/sentinel.js")
        .is_file());
}

const WGET_NOTE: &str = "Aviso: a v0.3.0 não tem sentinel update; para atualizar de novo use: wget -qO- https://raw.githubusercontent.com/MrWillian/sentinel/main/install-release.sh | sh\n";

#[test]
fn update_version_older_prints_revertido() {
    let fx = fixture("older", V040, "v0.3.0", Install::Copies);
    let out = update(pinned("v0.3.0"), &fx.env, &fx.paths);
    assert_eq!(out.code, 0, "{}", out.err);
    assert_eq!(
        out.out,
        format!("Revertido de v0.4.0 para v0.3.0.\n{WGET_NOTE}")
    );
    assert!(fx.bin("sentinel").contains("sentinel 0.3.0"));
}

#[test]
fn update_rollback_below_0_4_0_prints_the_wget_note() {
    let fx = fixture("note", Version(0, 4, 1), "v0.3.0", Install::Copies);
    let out = update(pinned("0.3.0"), &fx.env, &fx.paths);
    assert!(out.out.ends_with(WGET_NOTE), "{}", out.out);
    // v0.4.0 and above have `sentinel update`: no note.
    for (target, installed) in [("v0.4.0", Version(0, 5, 0)), ("v0.4.1", Version(0, 5, 0))] {
        let fx = fixture("nonote", installed, target, Install::Copies);
        let out = update(pinned(target), &fx.env, &fx.paths);
        assert_eq!(out.code, 0, "{}", out.err);
        assert!(out.out.starts_with("Revertido"), "{}", out.out);
        assert!(!out.out.contains("Aviso"), "{target}: {}", out.out);
    }
}

#[test]
fn update_version_newer_prints_atualizado() {
    let fx = fixture("pinned-newer", V030, "v0.4.0", Install::Copies);
    let out = update(pinned("0.4.0"), &fx.env, &fx.paths);
    assert_eq!(
        (out.code, out.out.as_str()),
        (0, "Atualizado de v0.3.0 para v0.4.0.\n"),
        "{}",
        out.err
    );
}

#[test]
fn update_restarts_active_daemon() {
    // An active daemon is left to the package's install, which restarts it: `update` neither
    // stops nor disables anything.
    let fx = fixture("active", V030, "v0.4.0", Install::Copies);
    fx.with_unit();
    let sys = FakeSystem::new(&fx.paths).state(true, true);
    let out = update_with(
        Options::default(),
        &fx.env,
        &fx.paths,
        &sys,
        &AtomicBool::new(false),
    );
    assert_eq!(out.code, 0, "{}", out.err);
    assert!(sys.calls().is_empty(), "{:?}", sys.calls());
    assert!(fx.log().starts_with("install\n"));
}

#[test]
fn update_stops_daemon_that_was_inactive() {
    let fx = fixture("inactive", V030, "v0.4.0", Install::Copies);
    fx.with_unit();
    let sys = FakeSystem::new(&fx.paths).state(false, true);
    let out = update_with(
        Options::default(),
        &fx.env,
        &fx.paths,
        &sys,
        &AtomicBool::new(false),
    );
    assert_eq!(out.code, 0, "{}", out.err);
    assert_eq!(
        sys.calls().last().unwrap(),
        "systemctl stop sentinel.service"
    );
    // A first install (no unit before) leaves the daemon to the installer.
    let fx = fixture("no-unit", V030, "v0.4.0", Install::Copies);
    let sys = FakeSystem::new(&fx.paths).state(false, false);
    update_with(
        Options::default(),
        &fx.env,
        &fx.paths,
        &sys,
        &AtomicBool::new(false),
    );
    assert!(sys.calls().is_empty(), "{:?}", sys.calls());
}

#[test]
fn update_keeps_disabled_daemon_disabled() {
    let fx = fixture("disabled", V030, "v0.4.0", Install::Copies);
    fx.with_unit();
    let sys = FakeSystem::new(&fx.paths).state(true, false);
    let out = update_with(
        Options::default(),
        &fx.env,
        &fx.paths,
        &sys,
        &AtomicBool::new(false),
    );
    assert_eq!(out.code, 0, "{}", out.err);
    // `disable` without `--now`: the running daemon keeps running, the next login skips it.
    assert_eq!(sys.calls(), ["systemctl disable sentinel.service"]);
}

#[test]
fn update_replaces_and_reopens_running_widget() {
    let fx = fixture("widget-running", V030, "v0.4.0", Install::OpensWidget);
    std::fs::write(fx.paths.home.join("widget.running"), "").unwrap();
    let sys = FakeSystem::new(&fx.paths);
    let out = update_with(
        Options::default(),
        &fx.env,
        &fx.paths,
        &sys,
        &AtomicBool::new(false),
    );
    assert_eq!(out.code, 0, "{}", out.err);
    assert!(fx.paths.home.join("widget.running").exists());
    assert!(
        !sys.calls().iter().any(|c| c.starts_with("stop_widget")),
        "{:?}",
        sys.calls()
    );
}

#[test]
fn update_closes_widget_the_installer_opened_when_none_ran() {
    let fx = fixture("widget-closed", V030, "v0.4.0", Install::OpensWidget);
    let sys = FakeSystem::new(&fx.paths);
    let out = update_with(
        Options::default(),
        &fx.env,
        &fx.paths,
        &sys,
        &AtomicBool::new(false),
    );
    assert_eq!(out.code, 0, "{}", out.err);
    assert!(!fx.paths.home.join("widget.running").exists());
    assert_eq!(sys.calls(), ["stop_widget installed"]);
}

#[test]
fn update_package_version_mismatch_refuses() {
    let paths = home("mismatch");
    let log = scratch("mismatch-log").join("install.log");
    let (bytes, sha) = package("0.9.9", &paths, &log, Install::Copies);
    let server = Server::release("v0.4.0", &bytes, &sha);
    let env = env(&server.base, V030);
    let out = update(Options::default(), &env, &paths);
    assert_eq!(out.code, 1);
    assert_eq!(
        out.err,
        "sentinel update: o pacote não é da versão v0.4.0\n"
    );
    assert!(!log.exists());
    assert_eq!(
        std::fs::read_to_string(paths.bin_file()).unwrap(),
        "old-sentinel"
    );
}

#[test]
fn update_concurrent_run_is_refused() {
    let fx = fixture("locked", V030, "v0.4.0", Install::Copies);
    std::fs::create_dir_all(&fx.paths.state_dir).unwrap();
    let held = std::fs::File::create(fx.paths.state_dir.join("update.lock")).unwrap();
    // SAFETY: `flock` on a descriptor this `File` owns.
    assert_eq!(
        unsafe { libc::flock(std::os::fd::AsRawFd::as_raw_fd(&held), libc::LOCK_EX) },
        0
    );
    let out = update(Options::default(), &fx.env, &fx.paths);
    assert_eq!(out.code, 1);
    assert_eq!(
        out.err,
        "sentinel update: já há outra atualização em andamento\n"
    );
    assert!(fx.log().is_empty());
    assert_eq!(fx.bin("sentinel"), "old-sentinel");
}

#[test]
fn update_removes_its_temp_dir_on_success_and_on_error() {
    let ok = fixture("temp-ok", V030, "v0.4.0", Install::Copies);
    assert_eq!(update(Options::default(), &ok.env, &ok.paths).code, 0);
    assert_eq!(ok.temp_left(), Vec::<String>::new());
    // The working folder was `0700` while the package ran (the fake install logs its mode).
    assert!(ok.log().contains("mode 700"), "{}", ok.log());

    let failed = fixture("temp-fail", V030, "v0.4.0", Install::Fails);
    assert_eq!(
        update(Options::default(), &failed.env, &failed.paths).code,
        1
    );
    assert_eq!(failed.temp_left(), Vec::<String>::new());

    // A package with an entry that must not be there: refused after the checksum matched.
    let paths = home("temp-bad");
    let mut builder = tar::Builder::new(flate2::write::GzEncoder::new(
        Vec::new(),
        flate2::Compression::fast(),
    ));
    let mut header = tar::Header::new_gnu();
    header.set_size(1);
    header.set_mode(0o755);
    builder
        .append_data(&mut header, "extra", &b"x"[..])
        .unwrap();
    let bytes = builder.into_inner().unwrap().finish().unwrap();
    let server = Server::release("v0.4.0", &bytes, &hex::encode(sha2::Sha256::digest(&bytes)));
    let env = env(&server.base, V030);
    let out = update(Options::default(), &env, &paths);
    assert_eq!(out.code, 1);
    assert!(
        out.err
            .starts_with("sentinel update: o pacote tem conteúdo inesperado: extra"),
        "{}",
        out.err
    );
    assert!(std::fs::read_dir(&env.tmp_dir).unwrap().next().is_none());
}

#[test]
fn update_interrupt_removes_temp_dir_and_reconciles() {
    let fx = fixture("interrupt", V030, "v0.4.0", Install::Slow);
    fx.with_unit();
    let sys = FakeSystem::new(&fx.paths).state(false, true);
    let flag = Arc::new(AtomicBool::new(false));
    let (marker, raised) = (fx.log.with_extension("started"), flag.clone());
    std::thread::spawn(move || {
        while !marker.exists() {
            std::thread::sleep(Duration::from_millis(10));
        }
        raised.store(true, std::sync::atomic::Ordering::SeqCst);
    });
    let out = update_with(Options::default(), &fx.env, &fx.paths, &sys, &flag);
    assert_eq!(out.code, 130, "{}", out.err);
    // The package's install ran to its end, then the daemon that was stopped was stopped again.
    assert!(fx.bin("sentinel").contains("sentinel 0.4.0"));
    assert_eq!(
        sys.calls().last().unwrap(),
        "systemctl stop sentinel.service"
    );
    assert_eq!(fx.temp_left(), Vec::<String>::new());
    // The install finished, so the exit 130 still says it did.
    assert_eq!(out.out, "Atualizado de v0.3.0 para v0.4.0.\n");
}

#[test]
fn update_runs_the_package_install_in_its_own_process_group() {
    // Ctrl-C reaches the whole foreground group; the install must not be in it.
    let fx = fixture("pgid", V030, "v0.4.0", Install::Copies);
    let out = update(Options::default(), &fx.env, &fx.paths);
    assert_eq!(out.code, 0, "{}", out.err);
    // SAFETY: `getpgrp` has no preconditions.
    let ours = unsafe { libc::getpgrp() };
    let logged = fx
        .log()
        .lines()
        .find_map(|l| l.strip_prefix("pgid ").map(String::from))
        .unwrap();
    assert_ne!(logged, ours.to_string(), "{}", fx.log());
}

#[test]
fn update_failed_install_that_changed_a_binary_says_so() {
    let fx = fixture("half", V030, "v0.4.0", Install::FailsAfterCopy);
    let out = update(Options::default(), &fx.env, &fx.paths);
    assert_eq!(out.code, 1);
    assert!(
        out.err
            .contains("a instalação de v0.4.0 falhou; a v0.3.0 continua instalada"),
        "{}",
        out.err
    );
    assert!(
        !out.err.contains("aviso: os binários em ")
            && !out.err.contains("mudaram durante a instalação que falhou"),
        "{}",
        out.err
    );
    // A failure that touched nothing does not warn.
    let fx = fixture("clean-fail", V030, "v0.4.0", Install::Fails);
    let out = update(Options::default(), &fx.env, &fx.paths);
    assert!(!out.err.contains("mudaram"), "{}", out.err);
}

// ---------------------------------------------------------------- T7: the real process

fn sentinel(home: &Path, tmp: &Path, base: &str) -> std::process::Command {
    let mut cmd = std::process::Command::new(env!("CARGO_BIN_EXE_sentinel"));
    cmd.env("HOME", home)
        .env("TMPDIR", tmp)
        .env("SENTINEL_RELEASE_BASE", base)
        .env("SENTINEL_INSECURE_TEST", "1")
        .env_remove("XDG_CONFIG_HOME")
        .env_remove("XDG_STATE_HOME")
        .env_remove("XDG_DATA_HOME");
    cmd
}

#[test]
fn check_with_version_is_usage_error_exit_2() {
    let dir = scratch("usage");
    let out = sentinel(&dir, &dir, "http://127.0.0.1:1")
        .args(["update", "--check", "--version", "v0.3.0"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("cannot be used with"), "{stderr}");
    assert!(
        stderr.contains("--check") && stderr.contains("--version"),
        "{stderr}"
    );
}

#[test]
fn update_is_listed_in_help() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_sentinel"))
        .arg("--help")
        .output()
        .unwrap();
    let help = String::from_utf8_lossy(&out.stdout);
    assert!(
        help.lines().any(|l| l.trim_start().starts_with("update")),
        "{help}"
    );
}

#[test]
fn update_sigint_during_download_removes_temp_and_exits_130() {
    // SHA256SUMS answers at once; the package sends its headers and ten bytes, then stalls.
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { return };
            let tx = tx.clone();
            std::thread::spawn(move || {
                let mut buf = [0u8; 4096];
                let n = stream.read(&mut buf).unwrap_or(0);
                let request = String::from_utf8_lossy(&buf[..n]).into_owned();
                if request.contains("SHA256SUMS") {
                    let sums = format!("{}  sentinel-v9.9.9-x86_64-linux.tar.gz\n", "0".repeat(64));
                    let _ = write!(
                        stream,
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{sums}",
                        sums.len()
                    );
                } else {
                    let _ = write!(
                        stream,
                        "HTTP/1.1 200 OK\r\nContent-Length: 1000000\r\n\r\n0123456789"
                    );
                    let _ = stream.flush();
                    tx.send(()).ok();
                    std::thread::sleep(Duration::from_secs(10));
                }
            });
        }
    });
    let dir = scratch("sigint");
    let tmp = scratch("sigint-tmp");
    let child = sentinel(&dir, &tmp, &base)
        .arg("update")
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    rx.recv_timeout(Duration::from_secs(10))
        .expect("the package was never requested");
    std::thread::sleep(Duration::from_millis(200));
    // SAFETY: signalling the child this test started.
    unsafe { libc::kill(child.id() as libc::pid_t, libc::SIGINT) };
    let out = child.wait_with_output().unwrap();
    assert_eq!(
        out.status.code(),
        Some(130),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let left: Vec<_> = std::fs::read_dir(&tmp).unwrap().flatten().collect();
    assert!(left.is_empty(), "{left:?}");
    // The signal came before any snapshot of the daemon: no systemctl, nothing in the home.
    assert!(!dir.join(".config").exists() && !dir.join(".local/state").exists());
}

// ---------------------------------------------------------------- T8: the README

#[test]
fn readme_documents_update() {
    let readme =
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("README.md")).unwrap();
    for needed in ["sentinel update", "--version", "--check"] {
        assert!(readme.contains(needed), "README without {needed}");
    }
    // The `wget` stays for the first install and for versions without `update`.
    assert!(readme.contains("wget -qO- https://raw.githubusercontent.com/MrWillian/sentinel/main/install-release.sh | sh"));
    assert!(readme.contains("first install"));
    assert!(readme.contains("Sentinel never updates itself"));
    assert!(!readme.contains("Run the install command again"));
}

// ---------------------------------------------------------------- T10: the network audit

/// The files that may use `ureq` for anything but the releases: the clients of the local
/// daemon (`hook`, `status`, the widget), which only ever talk to `127.0.0.1`.
const LOOPBACK_CLIENTS: [&str; 4] = [
    "src/hook.rs",
    "src/status.rs",
    "widget/src/api.rs",
    "widget/src/sse.rs",
];

#[test]
fn only_version_and_update_touch_the_network() {
    fn scan(dir: &Path, root: &Path, files: &mut Vec<(String, String)>) {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                scan(&path, root, files);
            } else if path.extension().is_some_and(|e| e == "rs") {
                let name = path.strip_prefix(root).unwrap().display().to_string();
                files.push((name, std::fs::read_to_string(&path).unwrap()));
            }
        }
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    scan(&root.join("src"), root, &mut files);
    scan(&root.join("widget/src"), root, &mut files);
    assert!(files.len() > 20, "the scan found {} files", files.len());

    let mut offenders = Vec::new();
    for (name, text) in &files {
        let releases_side = name == "src/version.rs" || name.starts_with("src/update/");
        if releases_side || !text.contains("ureq") {
            continue;
        }
        // Any other user of `ureq` is a client of the local daemon: listed, loopback only, no
        // https and no reference to the releases.
        let only_loopback_urls = text
            .match_indices("http://")
            .all(|(at, _)| text[at + "http://".len()..].starts_with("127.0.0.1"));
        let loopback = LOOPBACK_CLIENTS.contains(&name.as_str())
            && text.contains("http://127.0.0.1")
            && only_loopback_urls
            && !text.to_lowercase().contains("https")
            && !text.to_lowercase().contains("github");
        if !loopback {
            offenders.push(name.clone());
        }
    }
    assert!(offenders.is_empty(), "talks to the network: {offenders:?}");

    // The loopback rule bites: a file with another host is refused.
    let other = "ureq::get(\"http://127.0.0.1:1\"); ureq::get(\"http://example.test/x\")";
    assert!(!other
        .match_indices("http://")
        .all(|(at, _)| other[at + 7..].starts_with("127.0.0.1")));

    // The audit itself finds the files it is meant to allow, so it cannot pass by scanning nothing.
    for allowed in ["src/version.rs", "src/update/fetch.rs"] {
        assert!(
            files
                .iter()
                .any(|(n, t)| n == allowed && t.contains("ureq")),
            "{allowed}"
        );
    }
    for client in LOOPBACK_CLIENTS {
        assert!(
            files.iter().any(|(n, t)| n == client && t.contains("ureq")),
            "{client}"
        );
    }
}

/// Sentinel's Grok hook file, as `install` writes it.
fn grok_hooks(paths: &Paths) -> String {
    let command = format!(
        "\"{}\" hook --agent grok || true",
        paths.bin_file().display()
    );
    serde_json::json!({ "hooks": {
        "Stop": [{ "hooks": [{ "type": "command", "command": command, "timeout": 5 }] }]
    } })
    .to_string()
}

fn write_grok_hooks(paths: &Paths, file: &Path) -> PathBuf {
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, grok_hooks(paths)).unwrap();
    std::fs::write(file.with_file_name("orca-status.json"), b"{\"hooks\":{}}\n").unwrap();
    file.to_path_buf()
}

#[test]
fn downgrade_removes_grok_hooks() {
    // The old package's install sees the hook file already gone.
    let paths = home("rollback-grok");
    let file = write_grok_hooks(&paths, &paths.home.join("grok-custom/hooks/sentinel.json"));
    std::fs::create_dir_all(&paths.state_dir).unwrap();
    std::fs::write(
        paths.state_dir.join("install.json"),
        serde_json::json!({ "agents": { "integrated": {
            "grok": { "file": file.display().to_string() }
        } } })
        .to_string(),
    )
    .unwrap();
    let log = scratch("rollback-grok-log").join("install.log");
    let script = format!(
        "#!/bin/sh\ncase \"$1\" in\n--version) echo \"sentinel 0.5.0\" ;;\ninstall)\n  if [ -e \"{}\" ]; then echo present; else echo removed; fi >> \"{}\"\n  ;;\nesac\n",
        file.display(),
        log.display()
    );
    let (bytes, sha) = package_with_script(&paths, &script);
    let server = Server::release("v0.5.0", &bytes, &sha);
    let out = update(
        pinned("v0.5.0"),
        &env(&server.base, Version(0, 7, 0)),
        &paths,
    );
    assert_eq!(out.code, 0, "{}", out.err);
    assert_eq!(
        out.out,
        "Revertido de v0.7.0 para v0.5.0.\n\
         Integrações removidas antes do downgrade: Grok.\n"
    );
    assert_eq!(std::fs::read_to_string(&log).unwrap(), "removed\n");
    assert!(!file.exists());
    assert_eq!(
        std::fs::read(file.with_file_name("orca-status.json")).unwrap(),
        b"{\"hooks\":{}}\n"
    );

    // Below 0.5.0 the other integrations go too.
    let fx = fixture(
        "rollback-grok-all",
        Version(0, 7, 0),
        "v0.4.1",
        Install::Copies,
    );
    write_agent_record(&fx.paths, false);
    write_rollback_agents(&fx.paths, true);
    let file = write_grok_hooks(&fx.paths, &fx.paths.home.join(".grok/hooks/sentinel.json"));
    let out = update(pinned("v0.4.1"), &fx.env, &fx.paths);
    assert_eq!(out.code, 0, "{}", out.err);
    assert!(
        out.out
            .contains("Integrações removidas antes do downgrade: Cursor, opencode, Grok."),
        "{}",
        out.out
    );
    assert!(!file.exists());

    // A destination that knows Grok, and an upgrade, leave the file alone.
    for (tag, installed, target) in [
        ("rollback-grok-known", Version(0, 8, 0), "v0.7.0"),
        ("rollback-grok-upgrade", Version(0, 5, 0), "v0.6.0"),
    ] {
        let fx = fixture(tag, installed, target, Install::Copies);
        let file = write_grok_hooks(&fx.paths, &fx.paths.home.join(".grok/hooks/sentinel.json"));
        let out = update(pinned(target), &fx.env, &fx.paths);
        assert_eq!(out.code, 0, "{tag}: {}", out.err);
        assert!(!out.out.contains("removidas"), "{tag}: {}", out.out);
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            grok_hooks(&fx.paths),
            "{tag}"
        );
    }

    // A failed install puts the file back.
    let fx = fixture(
        "rollback-grok-restore",
        Version(0, 7, 0),
        "v0.5.0",
        Install::Fails,
    );
    let file = write_grok_hooks(&fx.paths, &fx.paths.home.join(".grok/hooks/sentinel.json"));
    let out = update(pinned("v0.5.0"), &fx.env, &fx.paths);
    assert_eq!(out.code, 1);
    assert!(
        out.err
            .contains("integrações removidas e restauradas: Grok"),
        "{}",
        out.err
    );
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        grok_hooks(&fx.paths)
    );
}

#[test]
fn downgrade_aborts_when_grok_cleanup_fails() {
    let fx = fixture(
        "rollback-grok-fail",
        Version(0, 7, 0),
        "v0.4.1",
        Install::Copies,
    );
    write_agent_record(&fx.paths, false);
    write_rollback_agents(&fx.paths, true);
    let hooks_path = fx.paths.home.join(".cursor/hooks.json");
    let hooks_before = std::fs::read(&hooks_path).unwrap();
    let plugin = fx.paths.home.join(".config/opencode/plugins/sentinel.js");
    let plugin_before = std::fs::read(&plugin).unwrap();
    // A folder where the file should be cannot be read nor removed.
    let file = fx.paths.home.join(".grok/hooks/sentinel.json");
    std::fs::create_dir_all(&file).unwrap();
    let out = update(pinned("v0.4.1"), &fx.env, &fx.paths);
    assert_eq!(out.code, 1);
    assert!(
        out.err
            .contains("não foi possível remover os hooks do Grok"),
        "{}",
        out.err
    );
    assert!(out.err.contains("o binário não foi trocado"), "{}", out.err);
    assert_eq!(fx.bin("sentinel"), "old-sentinel");
    assert!(fx.log().is_empty(), "the old package install ran");
    assert_eq!(std::fs::read(&hooks_path).unwrap(), hooks_before);
    assert_eq!(std::fs::read(&plugin).unwrap(), plugin_before);
    assert!(file.is_dir());
}
