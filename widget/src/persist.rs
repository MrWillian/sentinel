//! Window position and collapsed mode (WID-38, WID-45). Nothing else is written.

use sentinel::config::Paths;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Origin, expanded. Used when the file is missing or is not valid JSON.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Placement {
    pub x: i32,
    pub y: i32,
    pub collapsed: bool,
    /// On when the file has no `pinned` field (AD-021).
    #[serde(default = "pinned_default")]
    pub pinned: bool,
}

fn pinned_default() -> bool {
    true
}

impl Default for Placement {
    fn default() -> Self {
        Self {
            x: 0,
            y: 0,
            collapsed: false,
            pinned: true,
        }
    }
}

pub fn file(paths: &Paths) -> PathBuf {
    paths.state_dir.join("widget.json")
}

pub fn load(paths: &Paths) -> Placement {
    std::fs::read_to_string(file(paths))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

pub fn save(paths: &Paths, placement: &Placement) -> std::io::Result<()> {
    let path = file(paths);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(
        path,
        serde_json::to_string(placement).expect("placement serializes"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_paths(tag: &str) -> Paths {
        let home =
            std::env::temp_dir().join(format!("sentinel-place-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        Paths::from_vars(Some(home.to_str().unwrap()), None, None)
    }

    #[test]
    fn round_trip_position_and_mode() {
        let paths = temp_paths("round");
        let placement = Placement {
            x: 40,
            y: -8,
            collapsed: true,
            pinned: true,
        };
        save(&paths, &placement).unwrap();
        assert_eq!(load(&paths), placement);
        let _ = std::fs::remove_dir_all(&paths.home);
    }

    #[test]
    fn missing_or_invalid_uses_the_default() {
        let paths = temp_paths("missing");
        assert_eq!(load(&paths), Placement::default());
        assert!(!file(&paths).exists());
        std::fs::create_dir_all(&paths.state_dir).unwrap();
        std::fs::write(file(&paths), "{").unwrap();
        assert_eq!(
            load(&paths),
            Placement {
                x: 0,
                y: 0,
                collapsed: false,
                pinned: true,
            }
        );
        let _ = std::fs::remove_dir_all(&paths.home);
    }

    #[test]
    fn corrupted_files_use_the_default() {
        let paths = temp_paths("corrupt");
        std::fs::create_dir_all(&paths.state_dir).unwrap();
        let samples = [
            "{",
            r#"{"x":"no","y":1,"collapsed":false}"#,
            r#"{"x":1,"y":2,"collapsed":false,"snippet":"x"}"#,
            r#"{"x":2147483648,"y":0,"collapsed":false}"#,
            r#"{"x":1,"y":-2147483649,"collapsed":false}"#,
        ];
        for text in samples {
            std::fs::write(file(&paths), text).unwrap();
            assert_eq!(load(&paths), Placement::default(), "{text}");
        }
        let _ = std::fs::remove_dir_all(&paths.home);
    }

    #[test]
    fn file_holds_only_position_and_mode() {
        let paths = temp_paths("keys");
        save(
            &paths,
            &Placement {
                x: 1,
                y: 2,
                collapsed: false,
                pinned: true,
            },
        )
        .unwrap();
        let text = std::fs::read_to_string(file(&paths)).unwrap();
        let value: serde_json::Value = serde_json::from_str(&text).unwrap();
        let mut keys: Vec<_> = value.as_object().unwrap().keys().cloned().collect();
        keys.sort();
        assert_eq!(keys, vec!["collapsed", "pinned", "x", "y"]);
        assert!(
            !text.contains("snippet") && !text.contains("pending"),
            "{text}"
        );
        let _ = std::fs::remove_dir_all(&paths.home);
    }

    #[test]
    fn pinned_defaults_to_true() {
        let paths = temp_paths("pin");
        let off = Placement {
            x: 3,
            y: 4,
            collapsed: false,
            pinned: false,
        };
        save(&paths, &off).unwrap();
        assert_eq!(load(&paths), off);
        std::fs::write(file(&paths), r#"{"x":9,"y":8,"collapsed":true}"#).unwrap();
        assert_eq!(
            load(&paths),
            Placement {
                x: 9,
                y: 8,
                collapsed: true,
                pinned: true,
            }
        );
        let _ = std::fs::remove_dir_all(&paths.home);
    }
}
