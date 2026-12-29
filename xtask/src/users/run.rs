//! The users check's effects: it reads users.toml, takes today's date in
//! UTC, clones each named repository anonymously, searches its `.rs` files
//! and prints the report. The decisions are the pure functions of
//! [`users`](super).

use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::process::{Command, Stdio};

use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::TimeZone;

use super::{Lookup, REGISTER, Report, judge, parse};
use crate::ROOT;

/// Where the named repositories are cloned from.
const GITHUB: &str = "https://github.com";

/// Checks every feature of users.toml and writes the report to `out`.
/// Returns whether no feature is short. A register that does not parse is
/// an error.
pub(crate) fn check_users(out: &mut impl Write) -> io::Result<bool> {
    let path = Path::new(ROOT).join(REGISTER);
    let text = fs::read_to_string(&path)
        .map_err(|error| io::Error::other(format!("cannot read {REGISTER}: {error}")))?;
    let features = parse(&text).map_err(io::Error::other)?;
    let today: Date = TimeZone::UTC.to_datetime(Timestamp::now()).date();

    let clones = Path::new(ROOT).join("target/users");
    #[expect(
        clippy::disallowed_methods,
        reason = "this module owns the users check's file effects and resets the directory that it owns"
    )]
    let reset = match fs::remove_dir_all(&clones) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => fs::create_dir_all(&clones),
    };
    reset
        .map_err(|error| io::Error::other(format!("cannot reset {}: {error}", clones.display())))?;

    let mut judged = Vec::with_capacity(features.len());
    for feature in &features {
        let mut lookups = Vec::with_capacity(feature.users.len());
        for user in &feature.users {
            lookups.push((
                user.clone(),
                lookup(GITHUB, &clones, user, &feature.search)?,
            ));
        }
        judged.push(judge(feature, today, lookups));
    }
    let report = Report(judged);
    write!(out, "{report}")?;
    Ok(report.passes())
}

/// Clones `{base}/{repository}` into a folder under `clones`, trying twice,
/// and searches its `.rs` files for `search`.
///
/// The search is a plain text match (RUST-10): it finds the text in a
/// comment or a string as well as in code, so it can count a repository
/// that only mentions the feature. A review of the entry's pull request is
/// the check that the search text is specific; a Rust parser such as `syn`
/// replaces the match if that review is not enough.
#[expect(
    clippy::disallowed_methods,
    reason = "KIT-PROC-1: the users check runs git clone and git grep with no deadline of its own; a person at the terminal can stop it, and in CI only the users job's timeout-minutes ends it"
)]
pub(super) fn lookup(
    base: &str,
    clones: &Path,
    repository: &str,
    search: &str,
) -> io::Result<Lookup> {
    let dir = clones.join(repository.replace('/', "__"));
    let url = format!("{base}/{repository}");
    let mut fetched = false;
    for _ in 0..2 {
        // No credential reaches git: the helper is empty and git never asks
        // at a terminal, so a private or missing repository fails the clone.
        #[expect(
            clippy::disallowed_methods,
            reason = "this module owns the users check's process effects and runs git clone"
        )]
        let mut git = Command::new("git");
        let status = git
            .args([
                "-c",
                "credential.helper=",
                "clone",
                "--quiet",
                "--depth",
                "1",
                "--",
            ])
            .arg(&url)
            .arg(&dir)
            .env("GIT_TERMINAL_PROMPT", "0")
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map_err(|error| io::Error::other(format!("cannot run git: {error}")))?;
        if status.success() {
            fetched = true;
            break;
        }
        #[expect(
            clippy::disallowed_methods,
            reason = "this module owns the users check's file effects and removes a failed clone before it tries again"
        )]
        let _ = fs::remove_dir_all(&dir);
    }
    if !fetched {
        return Ok(Lookup::NotCloned);
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "this module owns the users check's process effects and runs git grep"
    )]
    let mut git = Command::new("git");
    let output = git
        .args([
            "grep",
            "--quiet",
            "--fixed-strings",
            "-e",
            search,
            "--",
            "*.rs",
        ])
        .current_dir(&dir)
        .stdin(Stdio::null())
        .output()
        .map_err(|error| io::Error::other(format!("cannot run git: {error}")))?;
    // git grep exits with 0 when a file matches, with 1 when none does, and
    // with any other code when it fails.
    match output.status.code() {
        Some(0) => Ok(Lookup::Uses),
        Some(1) => Ok(Lookup::NoMatch),
        _ => Err(io::Error::other(format!(
            "git grep in the clone of {repository} failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ))),
    }
}
