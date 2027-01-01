//! The widget's log file (AD-037). Where stderr goes depends on who started the
//! widget: `sentinel install` opens it on `/dev/null`, and the autostart sends it
//! wherever the desktop does (the user journal on GNOME). The failures that matter
//! go to `~/.local/state/sentinel/widget.log`, which the owner can always read.

use sentinel::config::Paths;
use std::fs;
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::PathBuf;

/// Rotate once the file passes this size, so a long-running widget cannot fill
/// the disk: the current file becomes `widget.log.1` and a new one starts.
const MAX_BYTES: u64 = 256 * 1024;

#[derive(Clone)]
pub struct Log {
    path: PathBuf,
}

impl Log {
    pub fn new(paths: &Paths) -> Self {
        Self {
            path: paths.state_dir.join("widget.log"),
        }
    }

    pub fn path(&self) -> &PathBuf {
        &self.path
    }

    /// Appends one line, stamped with the local time. A log that cannot be
    /// written is dropped silently: it must never take the widget down.
    pub fn write(&self, line: &str) {
        self.rotate_if_needed();
        if let Some(dir) = self.path.parent() {
            let mut builder = fs::DirBuilder::new();
            builder.recursive(true).mode(0o700);
            let _ = builder.create(dir);
            if fs::metadata(dir)
                .map(|meta| meta.permissions().mode() & 0o777 != 0o700)
                .unwrap_or(false)
            {
                let _ = fs::set_permissions(dir, fs::Permissions::from_mode(0o700));
            }
        }
        let stamp = gtk4::glib::DateTime::now_local()
            .ok()
            .and_then(|now| now.format("%Y-%m-%d %H:%M:%S").ok())
            .map(|text| text.to_string())
            .unwrap_or_else(|| "?".to_string());
        if let Ok(mut file) = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
        {
            let _ = writeln!(file, "{stamp} {line}");
        }
    }

    fn rotate_if_needed(&self) {
        let too_big = fs::metadata(&self.path)
            .map(|meta| meta.len() > MAX_BYTES)
            .unwrap_or(false);
        if too_big {
            let _ = fs::rename(&self.path, self.path.with_extension("log.1"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::SystemTime;

    fn paths() -> Paths {
        let home = std::env::temp_dir().join(format!(
            "sentinel-log-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = fs::remove_dir_all(&home);
        Paths::from_vars(Some(home.to_str().unwrap()), None, None)
    }

    #[test]
    fn a_line_is_appended_to_the_state_file() {
        let paths = paths();
        let log = Log::new(&paths);
        log.write("first");
        log.write("second");
        let text = fs::read_to_string(&log.path).unwrap();
        assert!(text.contains("first"), "{text}");
        assert!(text.contains("second"), "{text}");
        assert_eq!(text.lines().count(), 2, "{text}");
        let _ = fs::remove_dir_all(&paths.home);
    }

    #[test]
    fn a_big_file_rotates_once_and_a_new_one_starts() {
        let paths = paths();
        let log = Log::new(&paths);
        fs::create_dir_all(&paths.state_dir).unwrap();
        fs::write(&log.path, vec![b'x'; MAX_BYTES as usize + 1]).unwrap();
        log.write("after the big one");
        let rotated = log.path.with_extension("log.1");
        assert_eq!(
            fs::metadata(&rotated).unwrap().len(),
            MAX_BYTES + 1,
            "the old file is kept aside"
        );
        let text = fs::read_to_string(&log.path).unwrap();
        assert!(text.contains("after the big one"), "{text}");
        assert!(text.len() < 100, "the new file starts clean: {text:?}");
        let _ = fs::remove_dir_all(&paths.home);
    }
}
