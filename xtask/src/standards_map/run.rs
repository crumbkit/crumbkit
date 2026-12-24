//! The standards-map command's effects: it reads the adoption map, its
//! index and the workspace version, runs git and trew's write-index, writes
//! the moved map and index, and prints the outcome. The decisions are the
//! pure functions of [`standards_map`].

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::standards_map::{self, Adopted, Outcome, Step, Stop};
use crate::{ROOT, git_in};

/// Runs [`move_standards_map`] on the repository and reports its outcome as
/// one line on `out`. When the map moved, it also prints the new version on
/// standard output, which the release workflow reads. Returns false when a
/// person must write the change.
pub(crate) fn run_standards_map(
    trew: &Path,
    standards: &Path,
    out: &mut impl Write,
) -> io::Result<bool> {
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
pub(super) fn move_standards_map(
    root: &Path,
    trew: &Path,
    standards: &Path,
) -> io::Result<Outcome> {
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
