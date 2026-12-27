//! Config and XDG paths. Every path comes from `Paths` so tests can point to a temp dir.

use serde::Deserialize;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paths {
    pub home: PathBuf,
    /// `$XDG_CONFIG_HOME/sentinel`: `config.json` and `token`.
    pub config_dir: PathBuf,
    /// `$XDG_STATE_HOME/sentinel`: `events.jsonl`.
    pub state_dir: PathBuf,
    /// `$XDG_DATA_HOME`, or `$HOME/.local/share`.
    pub data_home: PathBuf,
}

impl Paths {
    pub fn from_env() -> Paths {
        let var = |k: &str| std::env::var(k).ok();
        let mut paths = Paths::from_vars(
            var("HOME").as_deref(),
            var("XDG_CONFIG_HOME").as_deref(),
            var("XDG_STATE_HOME").as_deref(),
        );
        if let Some(data) = var("XDG_DATA_HOME").filter(|value| !value.is_empty()) {
            paths.data_home = PathBuf::from(data);
        }
        paths
    }

    /// Empty values count as unset, as the XDG spec says.
    pub fn from_vars(
        home: Option<&str>,
        xdg_config: Option<&str>,
        xdg_state: Option<&str>,
    ) -> Paths {
        let set = |v: Option<&str>| v.filter(|s| !s.is_empty()).map(PathBuf::from);
        let home = set(home).unwrap_or_else(|| PathBuf::from("/"));
        let config = set(xdg_config).unwrap_or_else(|| home.join(".config"));
        let state = set(xdg_state).unwrap_or_else(|| home.join(".local/state"));
        Paths {
            config_dir: config.join("sentinel"),
            state_dir: state.join("sentinel"),
            data_home: home.join(".local/share"),
            home,
        }
    }

    pub fn config_file(&self) -> PathBuf {
        self.config_dir.join("config.json")
    }

    pub fn token_file(&self) -> PathBuf {
        self.config_dir.join("token")
    }

    pub fn events_file(&self) -> PathBuf {
        self.state_dir.join("events.jsonl")
    }

    pub fn bin_file(&self) -> PathBuf {
        self.home.join(".local/bin/sentinel")
    }

    /// Creates the state directory when needed and tightens its mode to 0700,
    /// including a directory that already existed with a wider mode.
    pub fn ensure_state_dir(&self) -> std::io::Result<()> {
        ensure_private_dir(&self.state_dir)
    }
}

/// Creates `dir` already with mode 0700 (on creation), and repairs an existing
/// directory whose mode is wider than that.
pub(crate) fn ensure_private_dir(dir: &Path) -> std::io::Result<()> {
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true).mode(0o700);
    builder.create(dir)?;
    let mode = std::fs::metadata(dir)?.permissions().mode() & 0o777;
    if mode != 0o700 {
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Config {
    pub port: u16,
    pub timeout_secs: u64,
    pub session_ttl_mins: u64,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            port: 7777,
            timeout_secs: 120,
            session_ttl_mins: 60,
        }
    }
}

impl Config {
    /// Missing or unreadable `config.json` yields the defaults; present keys override them.
    pub fn load(paths: &Paths) -> Config {
        std::fs::read_to_string(paths.config_file())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }
}

/// `widget_renderer` of `config.json` (AD-032): how the widget draws.
// SPEC_DEVIATION: T1 puts this as a field of `Config`; it is read on its own.
// Reason: a new field breaks the full struct literal in `tests/common/mod.rs`, which LEVE-17 keeps unchanged.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum WidgetRenderer {
    #[default]
    Leve,
    Padrao,
}

impl WidgetRenderer {
    pub fn parse(value: &str) -> Option<WidgetRenderer> {
        match value {
            "leve" => Some(WidgetRenderer::Leve),
            "padrao" => Some(WidgetRenderer::Padrao),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            WidgetRenderer::Leve => "leve",
            WidgetRenderer::Padrao => "padrao",
        }
    }

    /// Missing file, invalid JSON, missing key or unknown value yield `Leve`.
    pub fn load(paths: &Paths) -> WidgetRenderer {
        std::fs::read_to_string(paths.config_file())
            .ok()
            .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
            .and_then(|json| WidgetRenderer::parse(json.get("widget_renderer")?.as_str()?))
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_paths(tag: &str) -> Paths {
        let root =
            std::env::temp_dir().join(format!("sentinel-config-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let root = root.to_str().unwrap().to_string();
        Paths::from_vars(Some(&root), None, None)
    }

    #[test]
    fn defaults_are_port_7777_timeout_120_ttl_60() {
        let paths = temp_paths("defaults");
        let cfg = Config::load(&paths);
        assert_eq!(cfg.port, 7777);
        assert_eq!(cfg.timeout_secs, 120);
        assert_eq!(cfg.session_ttl_mins, 60);
    }

    #[test]
    fn config_json_overrides_defaults() {
        let paths = temp_paths("override");
        std::fs::create_dir_all(&paths.config_dir).unwrap();
        std::fs::write(paths.config_file(), r#"{"port": 9000, "timeout_secs": 30}"#).unwrap();
        let cfg = Config::load(&paths);
        assert_eq!(cfg.port, 9000);
        assert_eq!(cfg.timeout_secs, 30);
        assert_eq!(cfg.session_ttl_mins, 60);
        let _ = std::fs::remove_dir_all(&paths.home);
    }

    fn write_config(tag: &str, json: &str) -> Paths {
        let paths = temp_paths(tag);
        std::fs::create_dir_all(&paths.config_dir).unwrap();
        std::fs::write(paths.config_file(), json).unwrap();
        paths
    }

    #[test]
    fn widget_renderer_reads_padrao_and_leve() {
        let padrao = write_config("renderer-padrao", r#"{"widget_renderer": "padrao"}"#);
        assert_eq!(WidgetRenderer::load(&padrao), WidgetRenderer::Padrao);
        let leve = write_config("renderer-leve", r#"{"widget_renderer": "leve"}"#);
        assert_eq!(WidgetRenderer::load(&leve), WidgetRenderer::Leve);
        let _ = std::fs::remove_dir_all(&padrao.home);
        let _ = std::fs::remove_dir_all(&leve.home);
    }

    #[test]
    fn widget_renderer_defaults_to_leve() {
        let missing = temp_paths("renderer-missing");
        assert_eq!(WidgetRenderer::load(&missing), WidgetRenderer::Leve);
        for (tag, json) in [
            ("renderer-absent", r#"{"port": 9000}"#),
            ("renderer-unknown", r#"{"widget_renderer": "turbo"}"#),
            ("renderer-type", r#"{"widget_renderer": 3}"#),
            ("renderer-invalid", r#"{"widget_renderer": "padrao""#),
        ] {
            let paths = write_config(tag, json);
            assert_eq!(WidgetRenderer::load(&paths), WidgetRenderer::Leve, "{json}");
            let _ = std::fs::remove_dir_all(&paths.home);
        }
    }

    #[test]
    fn widget_renderer_key_does_not_disturb_the_daemon_config() {
        // The daemon's keys survive the new one, whatever its value.
        for (tag, value) in [
            ("daemon-padrao", r#""padrao""#),
            ("daemon-unknown", r#""turbo""#),
            ("daemon-type", "3"),
        ] {
            let json = format!(r#"{{"port": 9000, "widget_renderer": {value}}}"#);
            let paths = write_config(tag, &json);
            let cfg = Config::load(&paths);
            assert_eq!(cfg.port, 9000, "{json}");
            assert_eq!(cfg.timeout_secs, 120, "{json}");
            let _ = std::fs::remove_dir_all(&paths.home);
        }
        // A `config.json` written before the key existed still loads.
        let old = write_config("daemon-old", r#"{"port": 9001, "session_ttl_mins": 5}"#);
        let cfg = Config::load(&old);
        assert_eq!((cfg.port, cfg.session_ttl_mins), (9001, 5));
        assert_eq!(WidgetRenderer::load(&old), WidgetRenderer::Leve);
        let _ = std::fs::remove_dir_all(&old.home);
    }

    #[test]
    fn xdg_vars_override_home_defaults() {
        let d = Paths::from_vars(Some("/home/u"), None, None);
        assert_eq!(d.config_dir, PathBuf::from("/home/u/.config/sentinel"));
        assert_eq!(d.state_dir, PathBuf::from("/home/u/.local/state/sentinel"));
        assert_eq!(
            d.token_file(),
            PathBuf::from("/home/u/.config/sentinel/token")
        );
        assert_eq!(
            d.events_file(),
            PathBuf::from("/home/u/.local/state/sentinel/events.jsonl")
        );

        let x = Paths::from_vars(Some("/home/u"), Some("/cfg"), Some("/st"));
        assert_eq!(x.config_dir, PathBuf::from("/cfg/sentinel"));
        assert_eq!(x.state_dir, PathBuf::from("/st/sentinel"));

        let empty = Paths::from_vars(Some("/home/u"), Some(""), Some(""));
        assert_eq!(empty, d);
    }

    #[test]
    fn data_home_follows_xdg_data_home() {
        let previous = std::env::var("XDG_DATA_HOME").ok();
        let previous_home = std::env::var("HOME").ok();
        unsafe {
            std::env::set_var("HOME", "/home/u");
            std::env::set_var("XDG_DATA_HOME", "/data");
        }
        assert_eq!(Paths::from_env().data_home, PathBuf::from("/data"));
        unsafe {
            std::env::set_var("XDG_DATA_HOME", "");
        }
        assert_eq!(
            Paths::from_env().data_home,
            PathBuf::from("/home/u/.local/share")
        );
        unsafe {
            match previous {
                Some(value) => std::env::set_var("XDG_DATA_HOME", value),
                None => std::env::remove_var("XDG_DATA_HOME"),
            }
            match previous_home {
                Some(value) => std::env::set_var("HOME", value),
                None => std::env::remove_var("HOME"),
            }
        }
    }

    #[test]
    fn bin_file_is_home_local_bin_sentinel() {
        let d = Paths::from_vars(Some("/home/u"), None, None);
        assert_eq!(d.bin_file(), PathBuf::from("/home/u/.local/bin/sentinel"));

        let x = Paths::from_vars(Some("/home/u"), Some("/cfg"), Some("/st"));
        assert_eq!(x.bin_file(), PathBuf::from("/home/u/.local/bin/sentinel"));
    }

    #[test]
    fn ensure_state_dir_creates_0700_and_tightens_an_existing_open_dir() {
        use std::os::unix::fs::PermissionsExt;

        let paths = temp_paths("state-perms");
        assert!(!paths.state_dir.exists());
        paths.ensure_state_dir().unwrap();
        assert_eq!(
            std::fs::metadata(&paths.state_dir)
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o700
        );

        // An existing directory with open permissions is repaired.
        std::fs::set_permissions(&paths.state_dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        paths.ensure_state_dir().unwrap();
        assert_eq!(
            std::fs::metadata(&paths.state_dir)
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o700
        );
        let _ = std::fs::remove_dir_all(&paths.home);
    }
}
