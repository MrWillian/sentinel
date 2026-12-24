//! Copy and remove the installed binaries in `~/.local/bin`.

use std::fs;
use std::io;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};

/// Copies `src` onto `dest` (mode `0755`) via a temp file and `rename`.
/// Same file (`dev`+`ino`) is a no-op.
pub fn place(src: &Path, dest: &Path) -> Result<(), String> {
    if same_file(src, dest) {
        return Ok(());
    }
    let err = |e: io::Error| format!("não foi possível gravar {}: {e}", dest.display());
    let parent = dest
        .parent()
        .ok_or_else(|| err(io::Error::other("sem pasta")))?;
    fs::create_dir_all(parent).map_err(err)?;
    let tmp = parent.join(format!(".sentinel.tmp-{}", std::process::id()));
    remove_stale_temps(parent, &tmp);
    fs::copy(src, &tmp).map_err(err)?;
    let mut perms = fs::metadata(&tmp).map_err(err)?.permissions();
    perms.set_mode(0o755);
    fs::set_permissions(&tmp, perms).map_err(err)?;
    fs::rename(&tmp, dest).map_err(err)?;
    Ok(())
}

/// A binary put in place, with what it replaced kept aside until the install is known to work.
pub struct Placed {
    dest: PathBuf,
    /// Copy of the previous `dest`, when there was one.
    previous: Option<PathBuf>,
    /// `src` and `dest` were already the same file: there is nothing to restore.
    unchanged: bool,
}

impl Placed {
    /// `place`s `src` on `dest`, saving the old `dest` as `previous_name` beside it.
    /// On error `dest` is as it was and nothing extra is left.
    pub fn new(src: &Path, dest: &Path, previous_name: &str) -> Result<Placed, String> {
        if same_file(src, dest) {
            return Ok(Placed {
                dest: dest.to_path_buf(),
                previous: None,
                unchanged: true,
            });
        }
        let previous = dest.exists().then(|| dest.with_file_name(previous_name));
        if let Some(p) = &previous {
            fs::copy(dest, p)
                .map_err(|e| format!("não foi possível gravar {}: {e}", dest.display()))?;
        }
        if let Err(e) = place(src, dest) {
            if let Some(p) = &previous {
                let _ = fs::remove_file(p);
            }
            return Err(e);
        }
        Ok(Placed {
            dest: dest.to_path_buf(),
            previous,
            unchanged: false,
        })
    }

    /// Puts back what was there before.
    pub fn restore(&self) {
        if self.unchanged {
            return;
        }
        match &self.previous {
            Some(p) => {
                let _ = fs::rename(p, &self.dest);
            }
            None => {
                let _ = fs::remove_file(&self.dest);
            }
        }
    }

    /// Drops the saved copy.
    pub fn keep(&self) {
        if let Some(p) = &self.previous {
            let _ = fs::remove_file(p);
        }
    }
}

/// Deletes `dest`. Missing is fine; any other failure is a warning that names the path.
pub fn remove(dest: &Path) -> Option<String> {
    match fs::remove_file(dest) {
        Ok(()) => None,
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) => Some(format!("não foi possível remover {}: {e}", dest.display())),
    }
}

fn is_tmp_name(name: &str) -> bool {
    name == ".sentinel.tmp" || name.starts_with(".sentinel.tmp-")
}

/// Drops leftover temps from a crashed install (other PIDs, or the old shared name).
fn remove_stale_temps(dir: &Path, keep: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        let Some(name) = p.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if is_tmp_name(name) && p != keep {
            let _ = fs::remove_file(&p);
        }
    }
}

pub(crate) fn same_file(a: &Path, b: &Path) -> bool {
    let Ok(ma) = fs::metadata(a) else {
        return false;
    };
    let Ok(mb) = fs::metadata(b) else {
        return false;
    };
    ma.dev() == mb.dev() && ma.ino() == mb.ino()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;
    use std::sync::atomic::{AtomicU32, Ordering};

    fn temp_root(tag: &str) -> PathBuf {
        static N: AtomicU32 = AtomicU32::new(0);
        let root = std::env::temp_dir().join(format!(
            "sentinel-binary-{tag}-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        root
    }

    fn ino(path: &Path) -> u64 {
        fs::metadata(path).unwrap().ino()
    }

    fn mode(path: &Path) -> u32 {
        fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    #[test]
    fn place_copies_content_mode_0755_and_creates_dir() {
        let root = temp_root("copy");
        let src = root.join("src");
        fs::write(&src, b"payload-abc").unwrap();
        let dest = root.join("local/bin/sentinel");
        place(&src, &dest).unwrap();
        assert_eq!(fs::read(&dest).unwrap(), b"payload-abc");
        assert_eq!(mode(&dest), 0o755);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn place_same_file_keeps_content_and_inode() {
        let root = temp_root("same");
        let dest = root.join("sentinel");
        fs::write(&dest, b"keep-me").unwrap();
        let before = ino(&dest);
        place(&dest, &dest).unwrap();
        assert_eq!(fs::read(&dest).unwrap(), b"keep-me");
        assert_eq!(ino(&dest), before);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn place_replaces_existing_with_new_inode_and_no_temp() {
        let root = temp_root("replace");
        let src = root.join("src");
        fs::write(&src, b"new-bytes").unwrap();
        let dest = root.join("sentinel");
        fs::write(&dest, b"old-bytes").unwrap();
        let old_ino = ino(&dest);
        let mut old = fs::File::open(&dest).unwrap();
        place(&src, &dest).unwrap();
        assert_ne!(ino(&dest), old_ino);
        assert_eq!(fs::read(&dest).unwrap(), b"new-bytes");
        let mut leftover = Vec::new();
        old.read_to_end(&mut leftover).unwrap();
        assert_eq!(leftover, b"old-bytes");
        let temps: Vec<_> = fs::read_dir(&root)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .filter(|n| n.to_string_lossy().starts_with(".sentinel.tmp"))
            .collect();
        assert!(temps.is_empty(), "leftover temps: {temps:?}");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn place_removes_stale_temps_from_other_names() {
        let root = temp_root("stale");
        let src = root.join("src");
        fs::write(&src, b"new").unwrap();
        let dest = root.join("sentinel");
        fs::write(root.join(".sentinel.tmp"), b"old-shared").unwrap();
        fs::write(root.join(".sentinel.tmp-0"), b"other-pid").unwrap();
        place(&src, &dest).unwrap();
        let temps: Vec<_> = fs::read_dir(&root)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .filter(|n| is_tmp_name(&n.to_string_lossy()))
            .collect();
        assert!(temps.is_empty(), "leftover temps: {temps:?}");
        assert_eq!(fs::read(&dest).unwrap(), b"new");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn place_errors_when_dest_parent_is_a_file() {
        let root = temp_root("parent-file");
        let src = root.join("src");
        fs::write(&src, b"x").unwrap();
        let parent = root.join("not-a-dir");
        fs::write(&parent, b"file").unwrap();
        let dest = parent.join("sentinel");
        let err = place(&src, &dest).unwrap_err();
        assert!(
            err.contains(&dest.display().to_string()),
            "error should name dest: {err}"
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn remove_absent_returns_none() {
        let root = temp_root("absent");
        let dest = root.join("missing");
        assert_eq!(remove(&dest), None);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn remove_unwritable_returns_warning_with_path() {
        let root = temp_root("nowrite");
        let dir = root.join("locked");
        fs::create_dir_all(&dir).unwrap();
        let dest = dir.join("sentinel");
        fs::write(&dest, b"x").unwrap();
        let mut perms = fs::metadata(&dir).unwrap().permissions();
        perms.set_mode(0o555);
        fs::set_permissions(&dir, perms.clone()).unwrap();
        let warn = remove(&dest).expect("expected a warning");
        assert!(
            warn.contains(&dest.display().to_string()),
            "warning should name dest: {warn}"
        );
        perms.set_mode(0o755);
        fs::set_permissions(&dir, perms).unwrap();
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn placed_same_file_leaves_no_previous_copy_and_keeps_dest_on_restore() {
        let root = temp_root("placed-same");
        let path = root.join("sentinel");
        fs::write(&path, b"same").unwrap();
        let placed = Placed::new(&path, &path, ".prev").unwrap();
        assert!(!root.join(".prev").exists());
        placed.restore();
        assert_eq!(fs::read(&path).unwrap(), b"same");
        placed.keep();
        assert_eq!(fs::read(&path).unwrap(), b"same");
        let _ = fs::remove_dir_all(&root);
    }
}
