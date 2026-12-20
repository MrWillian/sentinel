//! Pure rules of a release: versions, the `SHA256SUMS` file and the URLs (UPD-10, UPD-11, UPD-26).
//!
//! The parsing rules are the ones of `install-release.sh` (`is_version`, `is_sha256` and the
//! loop over `SHA256SUMS`); the tests use the same inputs as `tests/install_release_sh.rs`.

use std::fmt;

/// An `X.Y.Z` version of digits only; the `v` prefix is optional on input.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(pub u64, pub u64, pub u64);

impl Version {
    /// Accepts `0.3.0` and `v0.3.0`; refuses `1.2`, `v1.2.3.4`, `v1.2.x`, `latest`, `v1..2`.
    pub fn parse(text: &str) -> Result<Version, String> {
        let bare = text.strip_prefix('v').unwrap_or(text);
        let mut numbers = [0u64; 3];
        let mut parts = bare.split('.');
        for slot in &mut numbers {
            *slot = parts
                .next()
                .filter(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
                .and_then(|p| p.parse().ok())
                .ok_or_else(|| format!("versão inválida: use vX.Y.Z ({text:?})"))?;
        }
        if parts.next().is_some() {
            return Err(format!("versão inválida: use vX.Y.Z ({text:?})"));
        }
        Ok(Version(numbers[0], numbers[1], numbers[2]))
    }
}

impl fmt::Display for Version {
    /// The tag form, `vX.Y.Z`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "v{}.{}.{}", self.0, self.1, self.2)
    }
}

/// The package line of a `SHA256SUMS`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub version: Version,
    pub tarball: String,
    pub sha256: String,
}

fn is_sha256(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// The first valid x86_64 package line; with `wanted`, only that version's. A `*` before the
/// name (sha256sum's binary mode) is dropped.
pub fn parse_sums(text: &str, wanted: Option<&Version>) -> Option<Entry> {
    text.lines().find_map(|line| {
        let mut fields = line.split_whitespace();
        let (sum, name) = (fields.next()?, fields.next()?);
        let name = name.strip_prefix('*').unwrap_or(name);
        let tag = name
            .strip_prefix("sentinel-")?
            .strip_suffix("-x86_64-linux.tar.gz")?;
        if !tag.starts_with('v') {
            return None;
        }
        let version = Version::parse(tag).ok()?;
        if wanted.is_some_and(|w| *w != version) || !is_sha256(sum) {
            return None;
        }
        Some(Entry {
            version,
            tarball: name.to_string(),
            sha256: sum.to_string(),
        })
    })
}

/// Where the `SHA256SUMS` lives: the latest release, or the pinned one.
pub fn sums_url(base: &str, wanted: Option<&Version>) -> String {
    match wanted {
        Some(v) => format!("{base}/download/{v}/SHA256SUMS"),
        None => format!("{base}/latest/download/SHA256SUMS"),
    }
}

pub fn tarball_url(base: &str, version: &Version, name: &str) -> String {
    format!("{base}/download/{version}/{name}")
}

#[cfg(test)]
mod tests {
    use super::*;

    const HASH: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    fn line(version: &str) -> String {
        format!("{HASH}  sentinel-{version}-x86_64-linux.tar.gz\n")
    }

    #[test]
    fn version_accepts_optional_v_prefix() {
        let plain = Version::parse("0.3.0").unwrap();
        assert_eq!(plain, Version::parse("v0.3.0").unwrap());
        assert_eq!(plain, Version(0, 3, 0));
        assert_eq!(
            sums_url("https://x", Some(&plain)),
            sums_url("https://x", Some(&Version::parse("v0.3.0").unwrap()))
        );
        assert_eq!(
            sums_url("https://x", Some(&plain)),
            "https://x/download/v0.3.0/SHA256SUMS"
        );
        assert_eq!(
            sums_url("https://x", None),
            "https://x/latest/download/SHA256SUMS"
        );
        assert_eq!(
            tarball_url("https://x", &plain, "a.tar.gz"),
            "https://x/download/v0.3.0/a.tar.gz"
        );
        for bad in [
            "1.2", "v1.2.3.4", "v1.2.x", "latest", "v1..2", "", "v", "1.2.", "v-1.2.3",
        ] {
            assert!(Version::parse(bad).is_err(), "{bad}");
        }
        assert!(Version(0, 10, 0) > Version(0, 9, 9));
    }

    #[test]
    fn parse_sums_matches_the_install_release_sh_rules() {
        let entry = parse_sums(&line("v1.4.0"), None).unwrap();
        assert_eq!(entry.version, Version(1, 4, 0));
        assert_eq!(entry.tarball, "sentinel-v1.4.0-x86_64-linux.tar.gz");
        assert_eq!(entry.sha256, HASH);

        // First valid line wins; invalid ones before it are skipped.
        let text = format!(
            "{}  outro-arquivo.tar.gz\nnada  sentinel-v1.0.0-x86_64-linux.tar.gz\n{}{}",
            "0".repeat(64),
            line("v1.4.0"),
            line("v1.3.0")
        );
        assert_eq!(parse_sums(&text, None).unwrap().version, Version(1, 4, 0));

        // `*` of sha256sum's binary mode.
        let star = format!("{HASH} *sentinel-v1.4.0-x86_64-linux.tar.gz\n");
        assert_eq!(parse_sums(&star, None).unwrap().tarball, entry.tarball);

        // The requested version only.
        assert_eq!(
            parse_sums(&text, Some(&Version(1, 3, 0))).unwrap().version,
            Version(1, 3, 0)
        );
        assert!(parse_sums(&text, Some(&Version(9, 9, 9))).is_none());

        // Hash of 63 or 65 digits, uppercase, other package, bad version, empty file.
        for bad in [
            format!("{}  sentinel-v1.4.0-x86_64-linux.tar.gz\n", &HASH[..63]),
            format!("{HASH}0  sentinel-v1.4.0-x86_64-linux.tar.gz\n"),
            format!(
                "{}  sentinel-v1.4.0-x86_64-linux.tar.gz\n",
                HASH.to_uppercase()
            ),
            format!("{HASH}  outro-arquivo.tar.gz\n"),
            format!("{HASH}  sentinel-v1.4-x86_64-linux.tar.gz\n"),
            format!("{HASH}  sentinel-1.4.0-x86_64-linux.tar.gz\n"),
            format!("{HASH}  sentinel-v1.4.0-aarch64-linux.tar.gz\n"),
            String::new(),
        ] {
            assert!(parse_sums(&bad, None).is_none(), "{bad:?}");
        }
    }
}
