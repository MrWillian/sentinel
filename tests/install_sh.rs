//! `./install.sh` compiles with Docker and then installs (INST-13, INST-14, INST-15).

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

fn temp_root(tag: &str) -> PathBuf {
    static N: AtomicU32 = AtomicU32::new(0);
    let root = std::env::temp_dir().join(format!(
        "sentinel-install-sh-{tag}-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    root
}

fn chmod_755(path: &Path) {
    let mut perms = std::fs::metadata(path).unwrap().permissions();
    perms.set_mode(0o755);
    std::fs::set_permissions(path, perms).unwrap();
}

fn write_exec(path: &Path, body: &str) {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).unwrap();
    }
    std::fs::write(path, body).unwrap();
    chmod_755(path);
}

fn stub(log: &Path, code: i32) -> String {
    format!(
        "#!/bin/sh\necho \"cwd=$(pwd)\" >> \"{}\"\necho \"args=$*\" >> \"{}\"\nexit {code}\n",
        log.display(),
        log.display()
    )
}

struct Fixture {
    root: PathBuf,
    script: PathBuf,
    cargo_log: PathBuf,
    sentinel_log: PathBuf,
}

fn fixture(tag: &str, cargo_code: i32, sentinel_code: i32) -> Fixture {
    let root = temp_root(tag);
    let script = root.join("install.sh");
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("install.sh"),
        &script,
    )
    .unwrap();
    chmod_755(&script);
    let cargo_log = root.join("cargo.log");
    let sentinel_log = root.join("sentinel.log");
    write_exec(&root.join("dev/cargo"), &stub(&cargo_log, cargo_code));
    write_exec(
        &root.join("target/release/sentinel"),
        &stub(&sentinel_log, sentinel_code),
    );
    Fixture {
        root,
        script,
        cargo_log,
        sentinel_log,
    }
}

fn run_from(script: &Path, cwd: &Path) -> std::process::Output {
    Command::new("/bin/sh")
        .arg(script)
        .current_dir(cwd)
        .output()
        .unwrap()
}

fn log_cwd(log: &Path) -> String {
    std::fs::read_to_string(log)
        .unwrap()
        .lines()
        .find_map(|l| l.strip_prefix("cwd=").map(String::from))
        .unwrap()
}

fn log_args(log: &Path) -> String {
    std::fs::read_to_string(log)
        .unwrap()
        .lines()
        .find_map(|l| l.strip_prefix("args=").map(String::from))
        .unwrap()
}

#[test]
fn install_sh_builds_then_installs() {
    let fx = fixture("ok", 0, 0);
    let elsewhere = fx.root.join("elsewhere");
    std::fs::create_dir(&elsewhere).unwrap();
    let out = run_from(&fx.script, &elsewhere);
    assert!(out.status.success(), "{:?}", out.status);
    let root = fx.root.canonicalize().unwrap();
    assert_eq!(Path::new(&log_cwd(&fx.cargo_log)), root);
    assert_eq!(log_args(&fx.cargo_log), "build --release");
    assert_eq!(Path::new(&log_cwd(&fx.sentinel_log)), root);
    assert_eq!(log_args(&fx.sentinel_log), "install");
    let _ = std::fs::remove_dir_all(&fx.root);
}

#[test]
fn install_sh_stops_when_build_fails() {
    let fx = fixture("build-fail", 3, 0);
    let out = run_from(&fx.script, &fx.root);
    assert_eq!(out.status.code(), Some(3), "{:?}", out.status);
    assert!(!fx.sentinel_log.exists());
    let _ = std::fs::remove_dir_all(&fx.root);
}

#[test]
fn install_sh_propagates_install_failure() {
    let fx = fixture("install-fail", 0, 4);
    let out = run_from(&fx.script, &fx.root);
    assert_eq!(out.status.code(), Some(4), "{:?}", out.status);
    let _ = std::fs::remove_dir_all(&fx.root);
}

#[test]
fn install_sh_runs_under_posix_sh() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("install.sh");
    let text = std::fs::read_to_string(&src).unwrap();
    assert!(
        text.starts_with("#!/bin/sh\n"),
        "shebang: {:?}",
        text.lines().next()
    );
    for banned in ["rustc", "rustup"] {
        assert!(!text.contains(banned), "{banned} in install.sh");
    }
    let cargo_hits: Vec<_> = text.match_indices("cargo").collect();
    assert_eq!(cargo_hits.len(), 1, "{text}");
    assert!(text.contains("dev/cargo"), "{text}");

    let fx = fixture("dash", 0, 0);
    let trap = fx.root.join("trap");
    std::fs::create_dir(&trap).unwrap();
    for name in ["cargo", "rustc", "rustup"] {
        let marker = fx.root.join(format!("called-{name}"));
        write_exec(
            &trap.join(name),
            &format!(
                "#!/bin/sh\necho called > \"{}\"\nexit 0\n",
                marker.display()
            ),
        );
    }
    let out = Command::new("/bin/dash")
        .arg(&fx.script)
        .current_dir(&fx.root)
        .env("PATH", format!("{}:/bin:/usr/bin", trap.display()))
        .output()
        .unwrap();
    assert!(out.status.success(), "{:?}", out.status);
    for name in ["cargo", "rustc", "rustup"] {
        assert!(
            !fx.root.join(format!("called-{name}")).exists(),
            "install.sh invoked {name} from PATH"
        );
    }
    let _ = std::fs::remove_dir_all(&fx.root);
}
