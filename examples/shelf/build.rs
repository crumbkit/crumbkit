//! Sets `SHELF_VERSION`, the version that `shelf --version` prints.
//!
//! A release build from a git checkout appends the commit as semver build
//! metadata, such as `0.1.0+git-951022a3a14a`, and adds `.dirty` when tracked
//! files have uncommitted changes. A development or test build, a build
//! without git and a build outside a checkout print the plain package
//! version.
//!
//! A development or test build runs no git, so a new commit, a rebase or a
//! branch switch rebuilds nothing (BASE-60 of crumbkit/rust-standards). Cargo
//! sets `PROFILE` to `release` for the release profile and for any profile
//! that inherits from it, and to `debug` for every other profile.
//!
//! This script runs git itself because it needs only three git commands. When
//! it needs more of git's metadata, such as tags or commit dates, replace it
//! with vergen-gitcl.

use std::process::Command;

fn main() {
    let package_version = env!("CARGO_PKG_VERSION");
    // Without this line, Cargo reruns the script whenever any file of the
    // package changes. The release path below adds its own watches.
    tell_cargo("cargo::rerun-if-changed=build.rs");
    let metadata = if is_release_build() {
        git_metadata()
    } else {
        None
    };
    let version = match metadata {
        Some(metadata) => format!("{package_version}+{metadata}"),
        None => package_version.to_owned(),
    };
    tell_cargo(&format!("cargo::rustc-env=SHELF_VERSION={version}"));
}

/// Returns whether Cargo builds with a release profile, which it reports by
/// setting `PROFILE` to `release`.
///
/// The script declares no `cargo::rerun-if-env-changed=PROFILE`. Cargo sets
/// `PROFILE` itself and keeps each profile's build script output in a
/// directory of its own, so a change of profile already runs the script in
/// that directory.
fn is_release_build() -> bool {
    #[expect(
        clippy::disallowed_methods,
        reason = "the build script owns shelf's build-time environment and reads Cargo's PROFILE to decide whether to run git (BASE-60)"
    )]
    let profile = std::env::var("PROFILE");
    profile.as_deref() == Ok("release")
}

/// Returns `git-<commit>`, with `.dirty` appended when tracked files differ
/// from the commit, or `None` when git cannot describe this checkout.
///
/// It also tells cargo to rerun this script when the commit, the index or
/// shelf's own sources change. An edit elsewhere in the repository changes the
/// dirty flag only at the next rerun, such as after `git add`.
fn git_metadata() -> Option<String> {
    let commit = git(&["rev-parse", "--short=12", "HEAD"])?;

    // `--git-path` resolves each path inside the git directory, which in a
    // worktree is not `.git/` at the repository root.
    for path in ["HEAD", "index", "packed-refs"] {
        tell_cargo(&format!(
            "cargo::rerun-if-changed={}",
            git(&["rev-parse", "--git-path", path])?
        ));
    }
    // On a branch, a new commit changes the branch's ref file and leaves HEAD
    // alone. A detached HEAD has no branch, and HEAD itself holds the commit.
    if let Some(branch) = git(&["symbolic-ref", "--quiet", "HEAD"]) {
        tell_cargo(&format!(
            "cargo::rerun-if-changed={}",
            git(&["rev-parse", "--git-path", &branch])?
        ));
    }
    tell_cargo("cargo::rerun-if-changed=src");

    // Untracked files do not make the build dirty, as with `git describe --dirty`.
    let changes = git(&["status", "--porcelain", "--untracked-files=no"])?;
    if changes.is_empty() {
        Some(format!("git-{commit}"))
    } else {
        Some(format!("git-{commit}.dirty"))
    }
}

/// Runs git with `args` and returns its trimmed output, or `None` when git is
/// missing or fails.
fn git(args: &[&str]) -> Option<String> {
    #[expect(
        clippy::disallowed_methods,
        reason = "the build script owns shelf's build-time process effects and runs git to read the commit, which prints one line and ends by itself (KIT-PROC-1)"
    )]
    let output = Command::new("git").args(args).output().ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8(output.stdout).ok()?;
    Some(text.trim().to_owned())
}

/// Prints one instruction to cargo, which reads a build script's standard
/// output. Clippy's `print_stdout` lint does not apply to build scripts.
fn tell_cargo(instruction: &str) {
    println!("{instruction}");
}
