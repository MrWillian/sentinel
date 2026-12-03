//! Config and XDG paths. Every path comes from `Paths` so tests can point to a temp dir.

use serde::Deserialize;
use std::path::PathBuf;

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
}
