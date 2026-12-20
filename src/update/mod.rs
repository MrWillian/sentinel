//! `sentinel update`: update and roll back from the published releases (AD-056).
//!
//! `run` takes everything by parameter (the base URL, the platform, the paths, the system, the
//! interrupt flag and both streams), so the tests reach every branch without the real network,
//! the real systemd or a graphical session.

pub mod fetch;
pub mod package;
pub mod release;

use crate::config::Paths;
use crate::installer::System;
use fetch::{FetchError, Scheme, Timeouts};
use release::{Entry, Version};
use std::cmp::Ordering;
use std::io::Write;
use std::sync::atomic::AtomicBool;

/// Largest `SHA256SUMS` accepted.
const SUMS_MAX_BYTES: u64 = 1024 * 1024;

/// What the command line asked for.
#[derive(Debug, Clone, Default)]
pub struct Options {
    pub check: bool,
    pub version: Option<String>,
}

/// Everything `run` reads from the machine.
#[derive(Debug, Clone)]
pub struct Env {
    /// The releases base, without a trailing slash.
    pub base: String,
    /// `SENTINEL_INSECURE_TEST=1`: a plain-http base is allowed.
    pub insecure_http: bool,
    /// The version of the binary that runs the command.
    pub installed: Version,
    /// `(os, arch)` as in `std::env::consts`.
    pub platform: (String, String),
    pub timeouts: Timeouts,
}

/// Why the flow stopped.
#[derive(Debug)]
enum Stop {
    Fail(String),
    Interrupted,
}

fn fail(message: impl Into<String>) -> Stop {
    Stop::Fail(message.into())
}

impl From<FetchError> for Stop {
    fn from(error: FetchError) -> Stop {
        match error {
            FetchError::Interrupted => Stop::Interrupted,
            other => Stop::Fail(other.to_string()),
        }
    }
}

/// Runs the command; the exit code is 0 when the question was answered or the release
/// installed, 1 on error and 130 when interrupted.
pub fn run(
    opts: &Options,
    env: &Env,
    paths: &Paths,
    sys: &dyn System,
    interrupted: &AtomicBool,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    match flow(opts, env, paths, sys, interrupted, out) {
        Ok(()) => 0,
        Err(Stop::Interrupted) => 130,
        Err(Stop::Fail(message)) => {
            let _ = writeln!(err, "sentinel update: {message}");
            1
        }
    }
}

fn flow(
    opts: &Options,
    env: &Env,
    _paths: &Paths,
    _sys: &dyn System,
    interrupted: &AtomicBool,
    out: &mut dyn Write,
) -> Result<(), Stop> {
    let wanted = match &opts.version {
        Some(text) => Some(Version::parse(text).map_err(|_| fail("versão inválida: use vX.Y.Z"))?),
        None => None,
    };
    if (env.platform.0.as_str(), env.platform.1.as_str()) != ("linux", "x86_64") {
        return Err(fail(format!(
            "sistema não suportado: {} {}. Há pacote só para Linux x86_64.",
            env.platform.0, env.platform.1
        )));
    }
    let policy = if env.insecure_http {
        Scheme::AllowHttp
    } else {
        Scheme::HttpsOnly
    };

    let sums_url = release::sums_url(&env.base, wanted.as_ref());
    let mut body = Vec::new();
    fetch::get(
        &sums_url,
        policy,
        env.timeouts,
        SUMS_MAX_BYTES,
        interrupted,
        &mut body,
    )
    .map_err(|error| match (error, &wanted) {
        (FetchError::NotFound(_), Some(version)) => {
            fail(format!("a versão {version} não existe nas releases"))
        }
        (other, _) => Stop::from(other),
    })?;
    let entry =
        release::parse_sums(&String::from_utf8_lossy(&body), wanted.as_ref()).ok_or_else(|| {
            fail(format!(
                "SHA256SUMS não tem a linha do pacote x86_64: {sums_url}"
            ))
        })?;

    let (installed, found) = (env.installed, entry.version);
    let say = |out: &mut dyn Write, line: String| {
        let _ = writeln!(out, "{line}");
    };
    match (opts.check, wanted.is_some(), installed.cmp(&found)) {
        (true, _, Ordering::Equal) => {
            say(out, format!("Já está na versão {found}, a mais recente."))
        }
        (false, _, Ordering::Equal) => say(out, format!("Já está na versão {found}.")),
        (true, _, Ordering::Greater) => say(
            out,
            format!(
                "A versão instalada ({installed}) é mais nova que a última publicada ({found})."
            ),
        ),
        (true, _, Ordering::Less) => say(
            out,
            format!("Há versão nova: {found} (instalada: {installed}). Rode: sentinel update"),
        ),
        (false, false, Ordering::Greater) => say(
            out,
            format!(
                "A versão instalada ({installed}) é mais nova que a última publicada ({found}); nada a fazer. Use --version para trocar."
            ),
        ),
        (false, _, _) => return install(env, &entry),
    }
    Ok(())
}

/// Downloads, verifies and installs `entry` (T6).
fn install(_env: &Env, _entry: &Entry) -> Result<(), Stop> {
    Err(fail("a instalação ainda não está disponível"))
}
