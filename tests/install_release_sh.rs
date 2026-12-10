//! `install-release.sh` against a fake release served by a stub `curl`/`wget` (PROD-08 to PROD-19).
//! `PATH` holds only the stubs and the few tools the script may use.

use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU32, Ordering};

const BASE: &str = "http://fixture/releases";
const TOOLS: [&str; 7] = ["mktemp", "mkdir", "rm", "cat", "gzip", "tar", "sha256sum"];

struct Fixture {
    root: PathBuf,
    bin: PathBuf,
    serve: PathBuf,
    home: PathBuf,
    tmp: PathBuf,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn write_exec(path: &Path, body: &str) {
    let _ = std::fs::remove_file(path);
    std::fs::write(path, body).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn real(tool: &str) -> PathBuf {
    ["/usr/bin", "/bin"]
        .iter()
        .map(|dir| Path::new(dir).join(tool))
        .find(|path| path.exists())
        .unwrap_or_else(|| panic!("{tool} not found"))
}

/// A stub downloader: echoes `FETCH <url>` and copies the served file to the `-o`/`-O` target.
fn downloader(serve: &Path) -> String {
    format!(
        "#!/bin/sh\nargs=$*; out=; url=\nwhile [ $# -gt 0 ]; do\n case $1 in -o|-O) out=$2; shift;; --proto) shift;; -*) ;; *) url=$1;; esac\n shift\ndone\necho \"FETCH $url\"\necho \"FLAGS $args\"\nf=\"{}/${{url#{BASE}/}}\"\n[ -f \"$f\" ] || exit 22\ncat \"$f\" > \"$out\"\n",
        serve.display()
    )
}

fn uname(system: &str, machine: &str) -> String {
    format!("#!/bin/sh\ncase $1 in -s) echo {system};; -m) echo {machine};; esac\n")
}

fn fixture() -> Fixture {
    static N: AtomicU32 = AtomicU32::new(0);
    let root = std::env::temp_dir().join(format!(
        "sentinel-release-sh-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = std::fs::remove_dir_all(&root);
    let fx = Fixture {
        bin: root.join("bin"),
        serve: root.join("serve"),
        home: root.join("home"),
        tmp: root.join("tmp"),
        root,
    };
    for dir in [&fx.bin, &fx.serve, &fx.home, &fx.tmp] {
        std::fs::create_dir_all(dir).unwrap();
    }
    for tool in TOOLS {
        symlink(real(tool), fx.bin.join(tool)).unwrap();
    }
    write_exec(&fx.bin.join("curl"), &downloader(&fx.serve));
    write_exec(&fx.bin.join("uname"), &uname("Linux", "x86_64"));
    fx
}

/// The stub `sentinel` of the package: records the call in `$HOME` and exits with `code`.
fn stub_sentinel(code: i32) -> String {
    format!("#!/bin/sh\necho \"INSTALL $*\"\necho \"$0 $*\" > \"$HOME/installed\"\nexit {code}\n")
}

/// Publishes a release; `latest` also makes it the latest one. Returns the tarball's SHA-256.
fn publish(fx: &Fixture, version: &str, files: &[(&str, &str)], latest: bool) -> String {
    let pack = fx.root.join(format!("pack-{version}"));
    std::fs::create_dir_all(&pack).unwrap();
    for (name, body) in files {
        write_exec(&pack.join(name), body);
    }
    let dir = fx.serve.join("download").join(version);
    std::fs::create_dir_all(&dir).unwrap();
    let tarball = format!("sentinel-{version}-x86_64-linux.tar.gz");
    let status = Command::new("tar")
        .arg("-C")
        .arg(&pack)
        .arg("-czf")
        .arg(dir.join(&tarball))
        .args(files.iter().map(|(name, _)| name))
        .status()
        .unwrap();
    assert!(status.success());
    let sums = Command::new("sha256sum")
        .arg(&tarball)
        .current_dir(&dir)
        .output()
        .unwrap()
        .stdout;
    std::fs::write(dir.join("SHA256SUMS"), &sums).unwrap();
    if latest {
        std::fs::create_dir_all(fx.serve.join("latest/download")).unwrap();
        std::fs::write(fx.serve.join("latest/download/SHA256SUMS"), &sums).unwrap();
    }
    String::from_utf8(sums).unwrap()[..64].to_string()
}

fn release(fx: &Fixture) -> String {
    publish(fx, "v1.4.0", &[("sentinel", &stub_sentinel(0))], true)
}

fn script() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("install-release.sh")
}

fn run_script(fx: &Fixture, script: &Path, envs: &[(&str, &str)]) -> Output {
    Command::new("/bin/dash")
        .arg(script)
        .env_clear()
        .env("PATH", &fx.bin)
        .env("HOME", &fx.home)
        .env("TMPDIR", &fx.tmp)
        .env("SENTINEL_RELEASE_BASE", BASE)
        .env("SENTINEL_INSECURE_TEST", "1")
        .envs(envs.iter().copied())
        .current_dir(&fx.root)
        .output()
        .unwrap()
}

fn run(fx: &Fixture) -> Output {
    run_script(fx, &script(), &[])
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

fn entries(dir: &Path) -> Vec<String> {
    std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect()
}

/// The failure left nothing behind and never ran the package.
fn assert_nothing_installed(fx: &Fixture, out: &Output) {
    assert!(!out.status.success(), "{out:?}");
    assert_eq!(entries(&fx.home), Vec::<String>::new());
    assert!(!stdout(out).contains("INSTALL"), "{}", stdout(out));
}

fn position(text: &str, part: &str) -> usize {
    text.find(part)
        .unwrap_or_else(|| panic!("missing {part:?} in:\n{text}"))
}

#[test]
fn announces_url_files_and_hashes_before_the_tarball() {
    let fx = fixture();
    let hash = release(&fx);
    let out = run(&fx);
    assert!(out.status.success(), "{out:?}");
    let text = stdout(&out);
    let tarball_url = format!("{BASE}/download/v1.4.0/sentinel-v1.4.0-x86_64-linux.tar.gz");
    let download = position(&text, &format!("FETCH {tarball_url}"));
    for announced in [
        "Versão: v1.4.0".to_string(),
        format!("Release: {BASE}/tag/v1.4.0"),
        format!("{BASE}/latest/download/SHA256SUMS"),
        format!("Arquivo: {tarball_url}"),
        format!("SHA-256: {hash}"),
        format!("Destino: {}/.local/bin", fx.home.display()),
    ] {
        assert!(position(&text, &announced) < download, "{announced}");
    }
}

#[test]
fn verifies_the_checksum_before_extracting() {
    let fx = fixture();
    // A shared log: the script silences `sha256sum`, so its stdout cannot carry the order.
    let log = fx.root.join("order");
    let note = |what: &str| format!("echo {what} >> \"{}\"", log.display());
    let package = format!("#!/bin/sh\n{}\n", note("INSTALL"));
    publish(&fx, "v1.4.0", &[("sentinel", &package)], true);
    for tool in ["sha256sum", "tar"] {
        write_exec(
            &fx.bin.join(tool),
            &format!(
                "#!/bin/sh\n{}\nexec {} \"$@\"\n",
                note(tool),
                real(tool).display()
            ),
        );
    }
    let out = run(&fx);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(
        std::fs::read_to_string(&log).unwrap(),
        "sha256sum\ntar\nINSTALL\n"
    );
}

#[test]
fn bad_or_missing_checksum_leaves_home_untouched() {
    for (sums, message) in [
        (
            format!("{}  sentinel-v1.4.0-x86_64-linux.tar.gz\n", "0".repeat(64)),
            "SHA-256 não confere",
        ),
        (
            format!("{}  outro-arquivo.tar.gz\n", "0".repeat(64)),
            "SHA256SUMS não tem a linha",
        ),
        (
            "nada  sentinel-v1.4.0-x86_64-linux.tar.gz\n".to_string(),
            "SHA256SUMS não tem a linha",
        ),
        (String::new(), "SHA256SUMS não tem a linha"),
    ] {
        let fx = fixture();
        release(&fx);
        std::fs::write(fx.serve.join("latest/download/SHA256SUMS"), &sums).unwrap();
        let out = run(&fx);
        assert_nothing_installed(&fx, &out);
        assert!(stderr(&out).contains(message), "{sums:?}: {}", stderr(&out));
    }
}

#[test]
fn sentinel_version_pins_the_download() {
    for asked in ["v1.2.0", "1.2.0"] {
        let fx = fixture();
        publish(&fx, "v1.2.0", &[("sentinel", &stub_sentinel(0))], false);
        release(&fx);
        let out = run_script(&fx, &script(), &[("SENTINEL_VERSION", asked)]);
        assert!(out.status.success(), "{out:?}");
        let text = stdout(&out);
        position(
            &text,
            &format!("FETCH {BASE}/download/v1.2.0/sentinel-v1.2.0-x86_64-linux.tar.gz"),
        );
        assert!(!text.contains("v1.4.0"), "{text}");
        assert!(!text.contains("/latest/"), "{text}");
    }
}

#[test]
fn failed_download_names_the_url_and_changes_nothing() {
    // A version that does not exist.
    let fx = fixture();
    release(&fx);
    let out = run_script(&fx, &script(), &[("SENTINEL_VERSION", "v9.9.9")]);
    assert_nothing_installed(&fx, &out);
    assert!(
        stderr(&out).contains(&format!("{BASE}/download/v9.9.9/SHA256SUMS")),
        "{}",
        stderr(&out)
    );

    // A tarball that cannot be fetched.
    let fx = fixture();
    release(&fx);
    std::fs::remove_file(
        fx.serve
            .join("download/v1.4.0/sentinel-v1.4.0-x86_64-linux.tar.gz"),
    )
    .unwrap();
    let out = run(&fx);
    assert_nothing_installed(&fx, &out);
    assert!(
        stderr(&out).contains("download/v1.4.0/sentinel-v1.4.0-x86_64-linux.tar.gz"),
        "{}",
        stderr(&out)
    );

    // Without an override the release is the project's on GitHub.
    let fx = fixture();
    let out = run_script(&fx, &script(), &[("SENTINEL_RELEASE_BASE", "")]);
    assert_nothing_installed(&fx, &out);
    assert!(
        stderr(&out)
            .contains("https://github.com/MrWillian/sentinel/releases/latest/download/SHA256SUMS"),
        "{}",
        stderr(&out)
    );

    // A version that is not one is refused before any request.
    let fx = fixture();
    release(&fx);
    let out = run_script(&fx, &script(), &[("SENTINEL_VERSION", "../../etc")]);
    assert_nothing_installed(&fx, &out);
    assert!(!stdout(&out).contains("FETCH"), "{}", stdout(&out));
}

#[test]
fn unsupported_machine_stops_before_downloading() {
    for (system, machine) in [
        ("Linux", "aarch64"),
        ("Linux", "armv7l"),
        ("Darwin", "x86_64"),
    ] {
        let fx = fixture();
        release(&fx);
        write_exec(&fx.bin.join("uname"), &uname(system, machine));
        let out = run(&fx);
        assert_nothing_installed(&fx, &out);
        assert!(!stdout(&out).contains("FETCH"), "{}", stdout(&out));
        assert!(stderr(&out).contains("Linux x86_64"), "{}", stderr(&out));
    }
}

#[test]
fn names_the_missing_program_and_accepts_wget() {
    for missing in ["tar", "sha256sum", "curl"] {
        let fx = fixture();
        release(&fx);
        std::fs::remove_file(fx.bin.join(missing)).unwrap();
        let out = run(&fx);
        assert_nothing_installed(&fx, &out);
        assert!(!stdout(&out).contains("FETCH"), "{}", stdout(&out));
        let named = if missing == "curl" {
            "curl ou wget"
        } else {
            missing
        };
        assert!(stderr(&out).contains(named), "{missing}: {}", stderr(&out));
    }
    let fx = fixture();
    release(&fx);
    std::fs::rename(fx.bin.join("curl"), fx.bin.join("wget")).unwrap();
    let out = run(&fx);
    assert!(out.status.success(), "{out:?}");
    assert!(fx.home.join("installed").exists());
}

#[test]
fn truncated_script_does_nothing() {
    let fx = fixture();
    release(&fx);
    let full = std::fs::read(script()).unwrap();
    let call = b"main \"$@\"\n";
    assert!(full.ends_with(call), "the last line must be the call");
    // Every prefix that ends before the final call is complete: all of them up to its last byte.
    let cut = fx.root.join("cut.sh");
    for end in 0..full.len() - call.len() + 3 {
        std::fs::write(&cut, &full[..end]).unwrap();
        let out = run_script(&fx, &cut, &[]);
        assert!(
            !stdout(&out).contains("FETCH"),
            "cut at byte {end} downloaded:\n{}",
            stdout(&out)
        );
        assert_eq!(entries(&fx.home), Vec::<String>::new(), "cut at byte {end}");
        assert_eq!(entries(&fx.tmp), Vec::<String>::new(), "cut at byte {end}");
    }
}

#[test]
fn temporary_files_are_removed_on_success_and_failure() {
    let ok = fixture();
    release(&ok);
    assert!(run(&ok).status.success());

    let bad_sum = fixture();
    release(&bad_sum);
    std::fs::write(
        bad_sum.serve.join("latest/download/SHA256SUMS"),
        format!("{}  sentinel-v1.4.0-x86_64-linux.tar.gz\n", "0".repeat(64)),
    )
    .unwrap();
    assert!(!run(&bad_sum).status.success());

    let failed_install = fixture();
    publish(
        &failed_install,
        "v1.4.0",
        &[("sentinel", &stub_sentinel(5))],
        true,
    );
    assert!(!run(&failed_install).status.success());

    for fx in [&ok, &bad_sum, &failed_install] {
        assert_eq!(entries(&fx.tmp), Vec::<String>::new());
    }
}

#[test]
fn propagates_the_install_exit_code() {
    let fx = fixture();
    publish(&fx, "v1.4.0", &[("sentinel", &stub_sentinel(7))], true);
    let out = run(&fx);
    assert_eq!(out.status.code(), Some(7), "{out:?}");
}

#[test]
fn runs_under_dash_without_dev_tools_or_sudo() {
    let fx = fixture();
    release(&fx);
    for banned in ["docker", "cargo", "rustc", "git", "sudo"] {
        write_exec(
            &fx.bin.join(banned),
            &format!("#!/bin/sh\necho CALLED-{banned}\nexit 1\n"),
        );
    }
    let out = run(&fx);
    assert!(out.status.success(), "{out:?}");
    assert!(!stdout(&out).contains("CALLED-"), "{}", stdout(&out));
    assert_eq!(
        std::fs::read_to_string(script()).unwrap().lines().next(),
        Some("#!/bin/sh")
    );
    // The package ran `install` and nothing else.
    let installed = std::fs::read_to_string(fx.home.join("installed")).unwrap();
    assert!(installed.ends_with("/sentinel install\n"), "{installed}");
}

#[test]
fn tarball_without_sentinel_changes_nothing() {
    let fx = fixture();
    publish(&fx, "v1.4.0", &[("outro", "#!/bin/sh\n")], true);
    let out = run(&fx);
    assert_nothing_installed(&fx, &out);
    assert!(stderr(&out).contains("sentinel"), "{}", stderr(&out));
}

#[test]
fn home_with_spaces_installs() {
    let mut fx = fixture();
    release(&fx);
    fx.home = fx.root.join("a home with spaces");
    std::fs::create_dir_all(&fx.home).unwrap();
    let out = run(&fx);
    assert!(out.status.success(), "{out:?}");
    assert!(fx.home.join("installed").exists());
}

#[test]
fn downloads_only_over_https_unless_a_test_says_otherwise() {
    for (tool, flags) in [
        ("curl", "--proto =https --tlsv1.2"),
        ("wget", "--https-only"),
    ] {
        let fx = fixture();
        release(&fx);
        if tool == "wget" {
            std::fs::rename(fx.bin.join("curl"), fx.bin.join("wget")).unwrap();
        }
        let out = run_script(&fx, &script(), &[("SENTINEL_INSECURE_TEST", "")]);
        let stdout = stdout(&out);
        assert!(
            stdout
                .lines()
                .any(|l| l.starts_with("FLAGS ") && l.contains(flags)),
            "{tool}: {stdout}"
        );
        let relaxed = run(&fx);
        let stdout = self::stdout(&relaxed);
        assert!(!stdout.contains(flags), "{tool}: {stdout}");
        let _ = std::fs::remove_dir_all(&fx.root);
    }
}
