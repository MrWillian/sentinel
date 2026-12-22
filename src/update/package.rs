//! SHA-256 of the download and a restricted extraction of the `.tar.gz` (UPD-25, UPD-28).

use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{self, Read};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

/// The only two entries a package may hold, regular files at the root.
const WANTED: [&str; 2] = ["sentinel", "sentinel-widget"];
/// Largest file extracted, to bound what a package can write.
const MAX_FILE: u64 = 100 * 1024 * 1024;

/// Lowercase hex SHA-256 of the file at `path`.
pub fn sha256_hex(path: &Path) -> io::Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut block = [0u8; 64 * 1024];
    loop {
        let read = file.read(&mut block)?;
        if read == 0 {
            break;
        }
        hasher.update(&block[..read]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

/// Extracts `sentinel` and `sentinel-widget` into `dest` (mode 0755). Any other entry, a
/// repeated one, a missing one or a file over 100 MiB is an error naming the entry.
pub fn extract(tarball: &Path, dest: &Path) -> Result<(), String> {
    extract_limited(tarball, dest, MAX_FILE)
}

fn extract_limited(tarball: &Path, dest: &Path, limit: u64) -> Result<(), String> {
    let file = File::open(tarball).map_err(|e| format!("{}: {e}", tarball.display()))?;
    let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(file));
    let entries = archive
        .entries()
        .map_err(|e| format!("pacote ilegível: {e}"))?;
    let mut seen = HashSet::new();
    for entry in entries {
        let mut entry = entry.map_err(|e| format!("pacote ilegível: {e}"))?;
        let name = String::from_utf8_lossy(&entry.path_bytes()).into_owned();
        let kind = entry.header().entry_type();
        if !kind.is_file() || !WANTED.contains(&name.as_str()) || !seen.insert(name.clone()) {
            return Err(format!("conteúdo inesperado no pacote: {name} ({kind:?})"));
        }
        if entry.size() > limit {
            return Err(format!(
                "conteúdo inesperado no pacote: {name} é grande demais"
            ));
        }
        let target = dest.join(&name);
        // create_new: never follow or overwrite a path that already exists.
        let mut out = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&target)
            .map_err(|e| format!("{}: {e}", target.display()))?;
        let copied = io::copy(&mut (&mut entry).take(limit + 1), &mut out)
            .map_err(|e| format!("{name}: {e}"))?;
        if copied > limit {
            return Err(format!(
                "conteúdo inesperado no pacote: {name} é grande demais"
            ));
        }
        fs::set_permissions(&target, fs::Permissions::from_mode(0o755))
            .map_err(|e| format!("{}: {e}", target.display()))?;
    }
    for name in WANTED {
        if !seen.contains(name) {
            return Err(format!("conteúdo inesperado no pacote: falta {name}"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    fn scratch(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("sentinel-pkg-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A header whose name is written raw, so `../x` and `/x` get through `tar`'s own checks.
    fn header(name: &str, kind: tar::EntryType, size: u64, link: Option<&str>) -> tar::Header {
        let mut h = tar::Header::new_gnu();
        h.as_old_mut().name[..name.len()].copy_from_slice(name.as_bytes());
        h.set_entry_type(kind);
        h.set_size(size);
        h.set_mode(0o644);
        if let Some(link) = link {
            h.set_link_name(link).unwrap();
        }
        h.set_cksum();
        h
    }

    type Item<'a> = (&'a str, tar::EntryType, &'a [u8], Option<&'a str>);

    fn pack(dir: &Path, items: &[Item]) -> std::path::PathBuf {
        let path = dir.join("p.tar.gz");
        let mut builder = tar::Builder::new(flate2::write::GzEncoder::new(
            File::create(&path).unwrap(),
            flate2::Compression::fast(),
        ));
        for (name, kind, body, link) in items {
            builder
                .append(&header(name, *kind, body.len() as u64, *link), *body)
                .unwrap();
        }
        builder.into_inner().unwrap().finish().unwrap();
        path
    }

    const REG: tar::EntryType = tar::EntryType::Regular;
    const GOOD: [Item; 2] = [
        ("sentinel", REG, b"daemon", None),
        ("sentinel-widget", REG, b"widget", None),
    ];

    #[test]
    fn sha256_matches_known_vectors_and_sha256sum() {
        let dir = scratch("sha");
        for (text, expected) in [
            (
                "",
                "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
            ),
            (
                "abc",
                "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
            ),
        ] {
            let file = dir.join("f");
            fs::write(&file, text).unwrap();
            assert_eq!(sha256_hex(&file).unwrap(), expected);
        }
        let file = dir.join("big");
        fs::write(&file, "x".repeat(200_000)).unwrap();
        if let Ok(out) = Command::new("sha256sum").arg(&file).output() {
            let out = String::from_utf8(out.stdout).unwrap();
            assert_eq!(sha256_hex(&file).unwrap(), out[..64]);
        }
        assert!(sha256_hex(&dir.join("missing")).is_err());
    }

    #[test]
    fn extract_accepts_the_good_package() {
        let dir = scratch("good");
        let out = dir.join("out");
        fs::create_dir(&out).unwrap();
        extract(&pack(&dir, &GOOD), &out).unwrap();
        assert_eq!(fs::read(out.join("sentinel")).unwrap(), b"daemon");
        assert_eq!(fs::read(out.join("sentinel-widget")).unwrap(), b"widget");
        let mode = fs::metadata(out.join("sentinel"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o755);
    }

    #[test]
    fn extract_rejects_unexpected_entries() {
        let cases: Vec<(&str, Vec<Item>)> = vec![
            ("../x", vec![("../x", REG, b"x", None)]),
            ("/x", vec![("/x", REG, b"x", None)]),
            (
                "pasta/",
                vec![("pasta/", tar::EntryType::Directory, b"", None)],
            ),
            (
                "sentinel",
                vec![(
                    "sentinel",
                    tar::EntryType::Symlink,
                    b"",
                    Some("/etc/passwd"),
                )],
            ),
            (
                "sentinel",
                vec![(
                    "sentinel",
                    tar::EntryType::Link,
                    b"",
                    Some("sentinel-widget"),
                )],
            ),
            ("extra", {
                let mut v = GOOD.to_vec();
                v.push(("extra", REG, b"x", None));
                v
            }),
            ("sentinel", {
                let mut v = GOOD.to_vec();
                v.push(("sentinel", REG, b"again", None));
                v
            }),
            ("falta sentinel-widget", vec![("sentinel", REG, b"d", None)]),
        ];
        for (needle, items) in cases {
            let dir = scratch("bad");
            let out = dir.join("out");
            fs::create_dir(&out).unwrap();
            let err = extract(&pack(&dir, &items), &out).unwrap_err();
            assert!(err.contains(needle), "{needle}: {err}");
            assert!(!out.join("x").exists() && !dir.join("x").exists());
        }
    }

    #[test]
    fn extract_rejects_a_file_over_the_limit() {
        let dir = scratch("big");
        let out = dir.join("out");
        fs::create_dir(&out).unwrap();
        let big = [0u8; 11];
        let items: [Item; 2] = [
            ("sentinel", REG, &big, None),
            ("sentinel-widget", REG, b"w", None),
        ];
        let err = extract_limited(&pack(&dir, &items), &out, 10).unwrap_err();
        assert!(
            err.contains("sentinel") && err.contains("grande demais"),
            "{err}"
        );
        assert!(extract_limited(&pack(&dir, &GOOD), &out, 10).is_ok());
    }

    #[test]
    fn extract_never_follows_an_existing_path() {
        let dir = scratch("exists");
        let out = dir.join("out");
        fs::create_dir(&out).unwrap();
        let victim = dir.join("victim");
        fs::write(&victim, "intacto").unwrap();
        std::os::unix::fs::symlink(&victim, out.join("sentinel")).unwrap();
        let err = extract(&pack(&dir, &GOOD), &out).unwrap_err();
        assert!(err.contains("sentinel"), "{err}");
        assert_eq!(fs::read_to_string(&victim).unwrap(), "intacto");
    }
}
