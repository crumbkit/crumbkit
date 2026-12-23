//! `cargo xtask` runs crumbkit's repository checks.
//!
//! `cargo xtask check` runs every check, `cargo xtask check docs` runs only the
//! checks on `docs/`, `cargo xtask ci-time` checks the median wall time of
//! recent pull-request CI runs, and `cargo xtask run-time` checks the median
//! wall time of whole shelf runs. `cargo xtask standards-map` moves the
//! adoption map to the release that the workspace version names, once that
//! release's tag exists. This module holds every effect: it reads the
//! command line, lists, reads and writes the repository's files, runs `gh`,
//! `git`, `cargo`, shelf and trew's write-index, prints the results and sets
//! the exit code. The checks and decisions themselves are pure functions in
//! [`check`], [`ci_time`], [`run_time`] and [`standards_map`].

mod check;
mod ci_time;
mod run_time;
mod standards_map;

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::{Duration, Instant};

use clap::{Parser, Subcommand};

use crate::check::{Commit, File, History, Selection};
use crate::standards_map::{Adopted, Outcome, Step, Stop};

#[cfg(test)]
mod tests;

/// The repository root, which is the parent of this package's directory.
const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/..");

/// Runs crumbkit's repository checks.
#[derive(Debug, PartialEq, Eq, Parser)]
#[command(bin_name = "cargo xtask")]
enum Cli {
    /// Runs every repository check, or only the checks on docs/.
    Check {
        #[command(subcommand)]
        scope: Option<Scope>,
    },
    /// Fails when the median wall time of the last 20 successful pull-request
    /// CI runs is over 240 seconds.
    CiTime,
    /// Builds shelf in release mode and fails when the median wall time of
    /// its runs of `books list` or `commands list --all --json --full` is
    /// over 30 ms.
    RunTime,
    /// Moves crumbkit-standards.toml and standards/crumbkit.toml to the
    /// release that the workspace version names, once its tag exists, and
    /// prints that version on standard output. It changes nothing when the
    /// map already names the workspace version or the tag does not exist,
    /// and fails, changing nothing, when a person must write the change.
    StandardsMap {
        /// A checkout of crumbkit/trew, whose scripts/write-index writes the
        /// index.
        #[arg(long)]
        trew: PathBuf,
        /// A clone of crumbkit/standards that holds the index's
        /// `groups_commit`.
        #[arg(long)]
        standards: PathBuf,
    },
}

/// A part of the repository checks that `check` can run on its own.
#[derive(Debug, PartialEq, Eq, Subcommand)]
enum Scope {
    /// Runs only the checks on docs/: the directory word check and the
    /// decision record checks.
    Docs,
}

/// Runs the check that the command line selects. The exit code is 0 when the
/// check passes, 1 when it fails or cannot run, and 2 when clap refuses the
/// command line.
fn main() -> ExitCode {
    let cli = Cli::parse();

    #[expect(
        clippy::disallowed_methods,
        reason = "main owns standard error, where xtask prints results and failures"
    )]
    let mut stderr = io::stderr().lock();

    let outcome = match cli {
        Cli::Check { scope: None } => check_repository(Selection::All, &mut stderr),
        Cli::Check {
            scope: Some(Scope::Docs),
        } => check_repository(Selection::Docs, &mut stderr),
        Cli::CiTime => check_ci_time(&mut stderr),
        Cli::RunTime => check_run_time(&mut stderr),
        Cli::StandardsMap { trew, standards } => run_standards_map(&trew, &standards, &mut stderr),
    };
    match outcome {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(error) => {
            // A failed write to standard error has nowhere else to be
            // reported, so main ignores it and the exit code still gives the
            // outcome.
            let _ = writeln!(stderr, "error: {error}");
            ExitCode::FAILURE
        }
    }
}

/// Runs the selected checks over the repository and writes each violation to
/// `out` as one line. Returns whether the repository passed.
fn check_repository(selection: Selection, out: &mut impl Write) -> io::Result<bool> {
    let files = read_files()?;
    let history = read_history()?;
    let violations = check::run(selection, &files, &history);
    for violation in &violations {
        writeln!(out, "{violation}")?;
    }
    Ok(violations.is_empty())
}

/// Measures the recent pull-request runs of the CI workflow and writes the
/// report to `out` as one line. Returns whether the median passes.
fn check_ci_time(out: &mut impl Write) -> io::Result<bool> {
    let report = ci_time::measure(&run_seconds()?);
    writeln!(out, "{report}")?;
    Ok(report.passes())
}

/// Returns the wall time in seconds of each of the last 20 successful runs of
/// the CI workflow that GitHub started for `pull_request` events.
///
/// `gh api` fetches the runs of the repository in the current directory, and
/// its built-in jq filter prints one number of seconds per run, so xtask
/// parses no JSON or dates. A run object has no completion time, so the filter
/// uses `updated_at`, which for a completed run is the time it finished.
#[expect(
    clippy::disallowed_methods,
    reason = "KIT-PROC-1: xtask runs `gh api` with no deadline or output limit of its own; a person at the terminal can stop it, and in CI only the nightly job's timeout-minutes ends it"
)]
fn run_seconds() -> io::Result<Vec<u64>> {
    let endpoint = format!(
        "repos/{{owner}}/{{repo}}/actions/workflows/{}/runs?event=pull_request&status=success&per_page={}",
        ci_time::WORKFLOW_FILE,
        ci_time::RUNS
    );
    #[expect(
        clippy::disallowed_methods,
        reason = "this module owns xtask's process effects and runs gh to read the CI runs"
    )]
    let mut gh = Command::new("gh");
    let output = gh
        .args([
            "api",
            &endpoint,
            "--jq",
            ".workflow_runs[] | (.updated_at | fromdate) - (.run_started_at | fromdate)",
        ])
        .current_dir(ROOT)
        .output()
        .map_err(|error| io::Error::other(format!("cannot run gh: {error}")))?;
    if !output.status.success() {
        let message = String::from_utf8_lossy(&output.stderr);
        return Err(io::Error::other(format!(
            "gh api failed: {}",
            message.trim()
        )));
    }
    let listing = String::from_utf8(output.stdout).map_err(io::Error::other)?;
    listing
        .lines()
        .map(|line| {
            line.parse().map_err(|_| {
                io::Error::other(format!(
                    "gh printed {line:?}, which is not a whole number of seconds"
                ))
            })
        })
        .collect()
}

/// Builds shelf in release mode, times its runs of each command in
/// [`run_time::COMMANDS`] and writes one line per command to `out`. Returns
/// whether every median passes.
#[expect(
    clippy::disallowed_methods,
    reason = "KIT-PROC-1: xtask runs cargo to build shelf with no deadline of its own; a person at the terminal can stop it, and in CI only the bench job's timeout-minutes ends it"
)]
fn check_run_time(out: &mut impl Write) -> io::Result<bool> {
    #[expect(
        clippy::disallowed_methods,
        reason = "this module owns xtask's process effects and runs cargo to build shelf"
    )]
    let mut cargo = Command::new("cargo");
    let built = cargo
        .args(["build", "--release", "--package", "shelf"])
        .current_dir(ROOT)
        .status()
        .map_err(|error| io::Error::other(format!("cannot run cargo: {error}")))?;
    if !built.success() {
        return Err(io::Error::other(
            "cargo build --release --package shelf failed",
        ));
    }
    // The path assumes cargo's default target directory, which is all that
    // crumbkit's CI and contributors use. A build into another directory,
    // such as one that CARGO_TARGET_DIR names, needs the path that cargo
    // reports with `--message-format=json` instead.
    let shelf = Path::new(ROOT).join("target/release/shelf");

    // Each run gets an empty home and XDG directories inside the target
    // directory, so it reads no person's aliases and writes to no person's
    // usage log, and every check starts from the same state.
    let home = Path::new(ROOT).join("target/run-time");
    #[expect(
        clippy::disallowed_methods,
        reason = "this module owns xtask's file effects and resets the directory that it owns"
    )]
    let reset = match fs::remove_dir_all(&home) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => fs::create_dir_all(&home),
    };
    reset.map_err(|error| io::Error::other(format!("cannot reset {}: {error}", home.display())))?;

    // The runs of the commands interleave, so a slow spell on the machine
    // affects every command alike.
    let mut times = vec![Vec::with_capacity(run_time::TIMED_RUNS); run_time::COMMANDS.len()];
    for round in 0..run_time::WARM_UP_RUNS + run_time::TIMED_RUNS {
        for (args, times) in run_time::COMMANDS.iter().zip(&mut times) {
            let time = time_run(&shelf, args, &home)?;
            if round >= run_time::WARM_UP_RUNS {
                times.push(time);
            }
        }
    }

    let mut passes = true;
    for (args, times) in run_time::COMMANDS.iter().zip(&times) {
        let timing = run_time::measure(&args.join(" "), times);
        writeln!(out, "{timing}")?;
        passes &= timing.passes();
    }
    Ok(passes)
}

/// Runs [`move_standards_map`] on the repository and reports its outcome as
/// one line on `out`. When the map moved, it also prints the new version on
/// standard output, which the release workflow reads. Returns false when a
/// person must write the change.
fn run_standards_map(trew: &Path, standards: &Path, out: &mut impl Write) -> io::Result<bool> {
    let outcome = move_standards_map(Path::new(ROOT), trew, standards)?;
    match &outcome {
        Outcome::Current(version) => {
            writeln!(out, "{} already names {version}", standards_map::MAP)?;
        }
        Outcome::Untagged(version) => writeln!(
            out,
            "the tag {} does not exist yet, so {} stays as it is",
            version.tag(),
            standards_map::MAP
        )?,
        Outcome::Moved(version) => {
            writeln!(
                out,
                "{} and {} now name {version}",
                standards_map::MAP,
                standards_map::INDEX
            )?;
            #[expect(
                clippy::disallowed_methods,
                reason = "this module owns standard output, where standards-map prints the version for the release workflow"
            )]
            let mut stdout = io::stdout().lock();
            writeln!(stdout, "{version}")?;
        }
        Outcome::Stopped(stop) => writeln!(out, "error: {stop}")?,
    }
    Ok(!matches!(outcome, Outcome::Stopped(_)))
}

/// Moves the adoption map of the repository at `root` and its index to the
/// release that the workspace version names, when that release's tag
/// exists, the profiles and baseline did not change since the map's
/// release, and write-index reproduces the committed index. `trew` is a
/// checkout of crumbkit/trew, and `standards` is a clone of
/// crumbkit/standards. The files change only when the outcome is
/// [`Outcome::Moved`].
fn move_standards_map(root: &Path, trew: &Path, standards: &Path) -> io::Result<Outcome> {
    let read = |path: &str| {
        fs::read_to_string(root.join(path))
            .map_err(|error| io::Error::other(format!("cannot read {path}: {error}")))
    };
    let map = read(standards_map::MAP)?;
    let index = read(standards_map::INDEX)?;
    let adopted = standards_map::adopted(&map).map_err(io::Error::other)?;
    let workspace =
        standards_map::workspace_version(&read("Cargo.toml")?).map_err(io::Error::other)?;
    let tag = tag_commit(root, &workspace.tag())?;

    let (from, to) = match standards_map::decide(&adopted, workspace, tag.as_deref()) {
        Ok(Step::Current(version)) => return Ok(Outcome::Current(version)),
        Ok(Step::Untagged(version)) => return Ok(Outcome::Untagged(version)),
        Ok(Step::Move { from, to }) => (from, to),
        Err(stop) => return Ok(Outcome::Stopped(stop)),
    };

    let mut diff = vec!["diff", "--name-only", &from.commit, &to.commit, "--"];
    diff.extend(standards_map::RULE_PATHS);
    let paths = git_in(root, &diff)?.lines().map(str::to_owned).collect();
    if let Err(stop) = standards_map::rules_unchanged(&from, &to, paths) {
        return Ok(Outcome::Stopped(stop));
    }

    let groups = standards_map::groups_commit(&index).map_err(io::Error::other)?;
    let clones = clones(root, standards)?;
    if write_index(trew, &clones, &groups, &from)? != index {
        return Ok(Outcome::Stopped(Stop::IndexNotReproduced { from }));
    }
    let new_index = write_index(trew, &clones, &groups, &to)?;
    let lines = standards_map::index_differences(&index, &new_index);
    if !lines.is_empty() {
        return Ok(Outcome::Stopped(Stop::IndexChanged { to, lines }));
    }

    let new_map = standards_map::rewrite_map(&map, &to).map_err(io::Error::other)?;
    for (path, contents) in [
        (standards_map::INDEX, new_index),
        (standards_map::MAP, new_map),
    ] {
        #[expect(
            clippy::disallowed_methods,
            reason = "this module owns xtask's file effects and rewrites the adoption map and its index"
        )]
        fs::write(root.join(path), contents)
            .map_err(|error| io::Error::other(format!("cannot write {path}: {error}")))?;
    }
    Ok(Outcome::Moved(to.version))
}

/// Returns the commit of the tag `tag` in the repository at `root`, or
/// `None` when the tag does not exist.
fn tag_commit(root: &Path, tag: &str) -> io::Result<Option<String>> {
    let reference = format!("refs/tags/{tag}");
    if git_in(root, &["tag", "--list", tag])?.trim().is_empty() {
        return Ok(None);
    }
    let commit = git_in(
        root,
        &["rev-parse", "--verify", &format!("{reference}^{{commit}}")],
    )?;
    Ok(Some(commit.trim().to_owned()))
}

/// Makes the folder that write-index reads its clones from, under the
/// repository's target directory: `crumbkit`, a clone of the repository at
/// `root`, and `standards`, a clone of `standards`. Both clones share their
/// source's objects, so they copy no history.
fn clones(root: &Path, standards: &Path) -> io::Result<PathBuf> {
    let dir = root.join("target/standards-map");
    #[expect(
        clippy::disallowed_methods,
        reason = "this module owns xtask's file effects and resets the directory that it owns"
    )]
    let reset = match fs::remove_dir_all(&dir) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => fs::create_dir_all(&dir),
    };
    reset.map_err(|error| io::Error::other(format!("cannot reset {}: {error}", dir.display())))?;
    for (source, name) in [(root, standards_map::STANDARD), (standards, "standards")] {
        let source = source.to_string_lossy();
        let target = dir.join(name);
        let target = target.to_string_lossy();
        git_in(
            root,
            &[
                "clone",
                "--quiet",
                "--no-checkout",
                "--shared",
                &source,
                &target,
            ],
        )?;
    }
    Ok(dir)
}

/// Runs trew's scripts/write-index over the clones in `clones` with the
/// crumbkit/standards commit `groups` and the release `release`, and returns
/// the index that it prints.
#[expect(
    clippy::disallowed_methods,
    reason = "KIT-PROC-1: xtask runs trew's write-index with no deadline or output limit of its own; a person at the terminal can stop it, and in CI only the standards-map job's timeout-minutes ends it"
)]
fn write_index(trew: &Path, clones: &Path, groups: &str, release: &Adopted) -> io::Result<String> {
    let script = trew.join("scripts/write-index");
    #[expect(
        clippy::disallowed_methods,
        reason = "this module owns xtask's process effects and runs trew's write-index"
    )]
    let mut sh = Command::new("sh");
    let output = sh
        .arg(&script)
        .arg(clones)
        .arg(format!("standards={groups}"))
        .arg(format!("{}={}", standards_map::STANDARD, release.commit))
        .arg(format!("source={}", standards_map::SOURCE))
        .stdin(Stdio::null())
        .output()
        .map_err(|error| io::Error::other(format!("cannot run {}: {error}", script.display())))?;
    if !output.status.success() {
        let message = String::from_utf8_lossy(&output.stderr);
        return Err(io::Error::other(format!(
            "write-index at {} failed: {}",
            release.version.tag(),
            message.trim()
        )));
    }
    String::from_utf8(output.stdout).map_err(io::Error::other)
}

/// Runs `shelf` with `args` once, with an environment that holds only `HOME`
/// and the XDG base directories under `home`, and returns its wall time. The
/// time covers starting the process, its run and reading its output.
#[expect(
    clippy::disallowed_methods,
    reason = "KIT-PROC-1: xtask times one run of shelf with no deadline or output limit of its own; a person at the terminal can stop it, and in CI only the bench job's timeout-minutes ends it"
)]
fn time_run(shelf: &Path, args: &[&str], home: &Path) -> io::Result<Duration> {
    #[expect(
        clippy::disallowed_methods,
        reason = "this module owns xtask's process effects and runs shelf to time it"
    )]
    let mut command = Command::new(shelf);
    command
        .args(args)
        .env_clear()
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", home.join("config"))
        .env("XDG_DATA_HOME", home.join("data"))
        .env("XDG_STATE_HOME", home.join("state"))
        .env("XDG_CACHE_HOME", home.join("cache"))
        .stdin(Stdio::null());
    let start = Instant::now();
    let output = command
        .output()
        .map_err(|error| io::Error::other(format!("cannot run {}: {error}", shelf.display())))?;
    let time = start.elapsed();
    if !output.status.success() {
        let message = String::from_utf8_lossy(&output.stderr);
        return Err(io::Error::other(format!(
            "shelf {} failed: {}",
            args.join(" "),
            message.trim()
        )));
    }
    Ok(time)
}

/// Lists the repository's files with `git ls-files`, including untracked files
/// that git does not ignore, and reads every one of them. The citation check
/// reads every text file, and the listing check needs every path, so that a
/// node record may link to any file in the repository.
#[expect(
    clippy::disallowed_methods,
    reason = "KIT-PROC-1: xtask lists the repository's files with git, which reads only the local repository and ends by itself, with no deadline of its own; in CI only the crumbkit job's timeout-minutes ends it"
)]
fn read_files() -> io::Result<Vec<File>> {
    #[expect(
        clippy::disallowed_methods,
        reason = "this module owns xtask's process effects and runs git to list the files"
    )]
    let mut git = Command::new("git");
    let output = git
        .args([
            "ls-files",
            "--cached",
            "--others",
            "--exclude-standard",
            "-z",
        ])
        .current_dir(ROOT)
        .output()
        .map_err(|error| io::Error::other(format!("cannot run git: {error}")))?;
    if !output.status.success() {
        let message = String::from_utf8_lossy(&output.stderr);
        return Err(io::Error::other(format!(
            "git ls-files failed: {}",
            message.trim()
        )));
    }
    let listing = String::from_utf8(output.stdout).map_err(io::Error::other)?;

    let mut files = Vec::new();
    // With -z, git separates paths with a NUL byte and does not quote them.
    for path in listing.split('\0').filter(|path| !path.is_empty()) {
        match fs::read(Path::new(ROOT).join(path)) {
            Ok(bytes) => files.push(File {
                path: path.to_owned(),
                // A file that is not UTF-8 text, such as an image, keeps its
                // path so that a link to it resolves, and has no contents,
                // because no check reads binary data.
                contents: String::from_utf8(bytes).unwrap_or_default(),
            }),
            // git still lists a tracked file that was deleted from the working
            // tree until the deletion is staged, and a deleted file has no
            // size to check.
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(io::Error::other(format!("cannot read {path}: {error}"))),
        }
    }
    Ok(files)
}

/// The branch that the history checks compare with.
const MAIN: &str = "origin/main";

/// Reads what the branch changed since its merge base with `origin/main`:
/// the decision records and changelogs at the merge base, and the commits
/// after it. A clone without `origin/main`, such as a shallow one, cannot
/// run the history checks, so this returns an error that says so.
fn read_history() -> io::Result<History> {
    let base = git(&["merge-base", "HEAD", MAIN])
        .map_err(|error| {
            io::Error::other(format!(
                "cannot find the merge base with {MAIN}, which the frozen record and \
                 docs trailer checks compare with; fetch {MAIN} with its history ({error})"
            ))
        })?
        .trim()
        .to_owned();

    let listing = git(&["ls-tree", "-r", "-z", "--name-only", &base])?;
    let mut files = Vec::new();
    // The checks read only the records and the changelogs, and they skip
    // any other file under docs/decisions/.
    for path in listing
        .split('\0')
        .filter(|path| path.starts_with("docs/decisions/") || path.ends_with("CHANGELOG.md"))
    {
        files.push(File {
            path: path.to_owned(),
            contents: git(&["show", &format!("{base}:{path}")])?,
        });
    }

    // With -z, git ends each commit's output with a NUL byte. The format puts
    // the abbreviated hash on the first line and the message after it.
    let log = git(&["log", "-z", "--format=%h%n%B", &format!("{base}..HEAD")])?;
    let commits = log
        .split('\0')
        .filter(|entry| !entry.trim().is_empty())
        .map(|entry| {
            let (id, message) = entry.split_once('\n').unwrap_or((entry, ""));
            Commit {
                id: id.to_owned(),
                message: message.to_owned(),
            }
        })
        .collect();
    Ok(History {
        base: files,
        commits,
    })
}

/// Runs git with `args` in the repository root and returns its standard
/// output, or an error with git's standard error when git fails.
fn git(args: &[&str]) -> io::Result<String> {
    git_in(Path::new(ROOT), args)
}

/// Runs git with `args` in the folder `dir` and returns its standard
/// output, or an error with git's standard error when git fails.
#[expect(
    clippy::disallowed_methods,
    reason = "KIT-PROC-1: xtask runs git on local repositories only, so each run ends by itself, with no deadline or output limit of its own; in CI only the timeout-minutes of the crumbkit or standards-map job ends it"
)]
fn git_in(dir: &Path, args: &[&str]) -> io::Result<String> {
    #[expect(
        clippy::disallowed_methods,
        reason = "this module owns xtask's process effects and runs git"
    )]
    let mut git = Command::new("git");
    let output = git
        .args(args)
        .current_dir(dir)
        .output()
        .map_err(|error| io::Error::other(format!("cannot run git: {error}")))?;
    if !output.status.success() {
        let message = String::from_utf8_lossy(&output.stderr);
        return Err(io::Error::other(format!(
            "git {} failed: {}",
            args.join(" "),
            message.trim()
        )));
    }
    String::from_utf8(output.stdout).map_err(io::Error::other)
}
