//! Local Bearer token: 32 random bytes as hex, file mode 0600 (RNF-03).

use crate::config::Paths;
use std::io::{self, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

/// Returns the existing token, or creates one when the file is missing.
pub fn ensure(paths: &Paths) -> io::Result<String> {
    if let Ok(existing) = read(paths) {
        return Ok(existing);
    }
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|e| io::Error::other(e.to_string()))?;
    let token = hex::encode(bytes);
    std::fs::create_dir_all(&paths.config_dir)?;
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(paths.token_file())?;
    // The file may have existed (empty) with a looser mode.
    file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
    file.write_all(token.as_bytes())?;
    Ok(token)
}

pub fn read(paths: &Paths) -> io::Result<String> {
    let token = std::fs::read_to_string(paths.token_file())?;
    let token = token.trim().to_string();
    if token.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "empty token file",
        ));
    }
    Ok(token)
}

/// Checks an `Authorization` header value against the token, in constant time.
pub fn matches(header: &str, token: &str) -> bool {
    let Some(given) = header.strip_prefix("Bearer ") else {
        return false;
    };
    let (a, b) = (given.as_bytes(), token.as_bytes());
    let mut diff = (a.len() != b.len()) as u8;
    for (i, expected) in b.iter().enumerate() {
        diff |= a.get(i).copied().unwrap_or(0) ^ expected;
    }
    diff == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_paths(tag: &str) -> Paths {
        let root =
            std::env::temp_dir().join(format!("sentinel-token-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let root = root.to_str().unwrap().to_string();
        Paths::from_vars(Some(&root), None, None)
    }

    #[test]
    fn ensure_creates_32_byte_hex_token_mode_600() {
        let paths = temp_paths("create");
        let token = ensure(&paths).unwrap();
        assert_eq!(token.len(), 64);
        assert!(token.chars().all(|c| c.is_ascii_hexdigit()));
        assert_eq!(hex::decode(&token).unwrap().len(), 32);
        let mode = std::fs::metadata(paths.token_file())
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
        assert_eq!(read(&paths).unwrap(), token);
        let _ = std::fs::remove_dir_all(&paths.home);
    }

    #[test]
    fn ensure_keeps_existing_token() {
        let paths = temp_paths("keep");
        let first = ensure(&paths).unwrap();
        let second = ensure(&paths).unwrap();
        assert_eq!(first, second);
        let _ = std::fs::remove_dir_all(&paths.home);
    }

    #[test]
    fn matches_rejects_wrong_or_missing_bearer() {
        let token = "ab".repeat(32);
        assert!(matches(&format!("Bearer {token}"), &token));
        assert!(!matches(&format!("Bearer {}", "cd".repeat(32)), &token));
        assert!(!matches("Bearer ", &token));
        assert!(!matches("", &token));
        assert!(!matches(&token, &token));
        assert!(!matches(&format!("Basic {token}"), &token));
        assert!(!matches(&format!("Bearer {token}x"), &token));
    }
}
