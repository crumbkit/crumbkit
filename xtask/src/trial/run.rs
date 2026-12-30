//! The release trial's effects: it reads the workspace's manifests and
//! release tags, clones the trial app anonymously, installs the app's own
//! toolchain, rewrites the app's manifests for each build, builds the app
//! twice in one target directory, runs its commands and prints the
//! summary. The decisions are the pure functions of [`trial`](super).

use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{self, Write};
use std::path::Path;
use std::process::{Command, Output, Stdio};

use super::{
    APP, BIN, COMMANDS, Crate, Screen, Side, Trial, add_patch, breaking, last_release, members,
    published, rewrite, unrewritten, workspace_version,
};
use crate::{ROOT, git, git_in};

/// Where the trial app is cloned from.
const GITHUB: &str = "https://github.com";

/// The lines of cargo's output that the summary keeps from a failed build.
const KEPT_LINES: usize = 60;

/// The variables that rustup and cargo set for xtask, or that a person may
/// have set, and that would make the app's build use crumbkit's toolchain
/// or settings in place of the app's own. The app's folder lies outside
/// the checkout, so crumbkit's `.cargo/config.toml` and
/// `rust-toolchain.toml` do not apply to it either.
const CLEARED: [&str; 7] = [
    "RUSTUP_TOOLCHAIN",
    "RUSTC",
    "RUSTDOC",
    "RUSTC_WRAPPER",
    "RUSTFLAGS",
    "CARGO_TARGET_DIR",
    "CARGO_BUILD_WARNINGS",
];

/// Runs the trial and writes its summary to `out`. Returns whether the
/// check passes: it fails only when the candidate build fails and the
/// published build succeeds. A trial that cannot run, such as one whose
/// clone fails, is an error.
pub(crate) fn run_trial(out: &mut impl Write) -> io::Result<bool> {
    let root = Path::new(ROOT);
    let manifest = read(&root.join("Cargo.toml"))?;
    let crates = workspace_crates(root, &manifest)?;
    let candidate = workspace_version(&manifest).map_err(io::Error::other)?;
    let tags = git(&["tag", "--list", "v*"])?;
    let last = last_release(&tags).ok_or_else(|| {
        io::Error::other("the clone has no release tag; fetch the tags with the history")
    })?;
    let breaking = breaking(&last, &candidate).map_err(io::Error::other)?;

    // The trial's folder is outside the checkout, so cargo and rustup read
    // no configuration or toolchain file of crumbkit's when they build the
    // app. Its name holds a hash of the checkout's path, so trials of two
    // checkouts on one machine use two folders. The folder stays after the
    // run, and `cargo clean` does not remove it.
    let mut hasher = DefaultHasher::new();
    root.hash(&mut hasher);
    let dir = std::env::temp_dir().join(format!("crumbkit-trial-{:016x}", hasher.finish()));
    #[expect(
        clippy::disallowed_methods,
        reason = "this module owns the trial's file effects and resets the directory that it owns"
    )]
    let reset = match fs::remove_dir_all(&dir) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => fs::create_dir_all(&dir),
    };
    reset.map_err(|error| io::Error::other(format!("cannot reset {}: {error}", dir.display())))?;

    let app = dir.join("app");
    clone(&format!("{GITHUB}/{APP}"), &app)?;
    install_toolchain(&app)?;
    let manifests = app_manifests(&app)?;

    let published = side(&app, &dir, &manifests, &crates, &last, false)?;
    let candidate = side(&app, &dir, &manifests, &crates, &candidate, true)?;
    let trial = Trial {
        published,
        candidate,
        breaking,
    };
    write!(out, "{trial}")?;
    Ok(trial.passes())
}

/// Reads a file as text, naming it in the error.
fn read(path: &Path) -> io::Result<String> {
    fs::read_to_string(path)
        .map_err(|error| io::Error::other(format!("cannot read {}: {error}", path.display())))
}

/// Returns the workspace's published crates, each with its folder in this
/// checkout.
pub(super) fn workspace_crates(root: &Path, manifest: &str) -> io::Result<Vec<Crate>> {
    let root = root.canonicalize()?;
    let mut crates = Vec::new();
    for member in members(manifest).map_err(io::Error::other)? {
        let dir = root.join(&member);
        let text = read(&dir.join("Cargo.toml"))?;
        if let Some(krate) = published(dir, &text).map_err(io::Error::other)? {
            crates.push(krate);
        }
    }
    Ok(crates)
}

/// Clones `url` into `dir` without a credential, trying twice.
#[expect(
    clippy::disallowed_methods,
    reason = "KIT-PROC-1: the trial runs git clone with no deadline of its own; a person at the terminal can stop it, and in CI only the trial job's timeout-minutes ends it"
)]
fn clone(url: &str, dir: &Path) -> io::Result<()> {
    for _ in 0..2 {
        // No credential reaches git: the helper is empty and git never asks
        // at a terminal, so the clone holds no token.
        #[expect(
            clippy::disallowed_methods,
            reason = "this module owns the trial's process effects and runs git clone"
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
            .arg(url)
            .arg(dir)
            .env("GIT_TERMINAL_PROMPT", "0")
            .stdin(Stdio::null())
            .status()
            .map_err(|error| io::Error::other(format!("cannot run git: {error}")))?;
        if status.success() {
            return Ok(());
        }
        #[expect(
            clippy::disallowed_methods,
            reason = "this module owns the trial's file effects and removes a failed clone before it tries again"
        )]
        let _ = fs::remove_dir_all(dir);
    }
    Err(io::Error::other(format!("cannot clone {url}")))
}

/// Returns a cargo or rustup command that runs in the app's folder with
/// the app's own toolchain file.
fn tool(program: &str, app: &Path) -> Command {
    #[expect(
        clippy::disallowed_methods,
        reason = "this module owns the trial's process effects and runs rustup and cargo in the app's folder"
    )]
    let mut command = Command::new(program);
    command.current_dir(app).stdin(Stdio::null());
    for name in CLEARED {
        command.env_remove(name);
    }
    command
}

/// Installs the toolchain that the app's `rust-toolchain.toml` pins.
#[expect(
    clippy::disallowed_methods,
    reason = "KIT-PROC-1: the trial runs rustup with no deadline of its own; in CI only the trial job's timeout-minutes ends it"
)]
fn install_toolchain(app: &Path) -> io::Result<()> {
    // The output is captured, so rustup's progress stays out of the summary.
    let output = tool("rustup", app)
        .args(["toolchain", "install"])
        .output()
        .map_err(|error| io::Error::other(format!("cannot run rustup: {error}")))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!(
            "rustup toolchain install failed in the clone of {APP}: {}",
            tail(&output.stderr)
        )))
    }
}

/// Returns each tracked `Cargo.toml` of the app, as a path from its root,
/// with its text as cloned.
fn app_manifests(app: &Path) -> io::Result<Vec<(String, String)>> {
    let listing = git_in(app, &["ls-files", "-z"])?;
    listing
        .split('\0')
        .filter(|path| *path == "Cargo.toml" || path.ends_with("/Cargo.toml"))
        .map(|path| Ok((path.to_owned(), read(&app.join(path))?)))
        .collect()
}

/// Builds the app with its crumbkit requirements pinned to `version`, and
/// with the patch to this checkout when `patched`, then runs each command
/// of [`COMMANDS`] with that build. Both builds share one target directory,
/// so the second compiles only what differs. The app's files are restored
/// from git first, so each build starts from the clone.
fn side(
    app: &Path,
    dir: &Path,
    manifests: &[(String, String)],
    crates: &[Crate],
    version: &str,
    patched: bool,
) -> io::Result<Side> {
    git_in(app, &["checkout", "--quiet", "--", "."])?;
    for (path, text) in manifests {
        let mut text = rewrite(text, crates, version);
        if patched && path == "Cargo.toml" {
            text = add_patch(&text, crates).map_err(io::Error::other)?;
        }
        let missed = unrewritten(path, &text, crates, version).map_err(io::Error::other)?;
        if !missed.is_empty() {
            return Err(io::Error::other(format!(
                "the trial did not pin these requirements to ={version}: {}",
                missed.join("; ")
            )));
        }
        #[expect(
            clippy::disallowed_methods,
            reason = "this module owns the trial's file effects and rewrites the manifests of its own clone"
        )]
        let written = fs::write(app.join(path), text);
        written?;
    }

    let target = dir.join("target");
    let built = build(app, &target)?;
    if !built.status.success() {
        return Ok(Side {
            version: version.to_owned(),
            screens: Err(tail(&built.stderr)),
        });
    }
    let binary = target.join("debug").join(BIN);
    let home = dir.join(if patched {
        "home-candidate"
    } else {
        "home-published"
    });
    let screens = COMMANDS
        .iter()
        .map(|args| screen(&binary, args, app, &home))
        .collect::<io::Result<Vec<_>>>()?;
    Ok(Side {
        version: version.to_owned(),
        screens: Ok(screens),
    })
}

/// Builds the app's binary into `target` and returns cargo's output.
/// Warnings are allowed, because a warning does not fail the trial.
#[expect(
    clippy::disallowed_methods,
    reason = "KIT-PROC-1: the trial runs cargo build with no deadline of its own; in CI only the trial job's timeout-minutes ends it"
)]
fn build(app: &Path, target: &Path) -> io::Result<Output> {
    tool("cargo", app)
        .args(["build", "--bin", BIN, "--target-dir"])
        .arg(target)
        .output()
        .map_err(|error| io::Error::other(format!("cannot run cargo: {error}")))
}

/// Returns the last [`KEPT_LINES`] lines of cargo's standard error.
fn tail(stderr: &[u8]) -> String {
    let text = String::from_utf8_lossy(stderr);
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(KEPT_LINES);
    lines[start..].join("\n")
}

/// Runs the app's `binary` with `args` in the app's folder and returns
/// what it printed. The run gets an environment that holds only `PATH`,
/// because the app runs git, and a home and XDG directories under `home`,
/// so it reads no person's settings.
#[expect(
    clippy::disallowed_methods,
    reason = "KIT-PROC-1: the trial runs the app's commands with no deadline of their own; in CI only the trial job's timeout-minutes ends them"
)]
fn screen(binary: &Path, args: &[&str], app: &Path, home: &Path) -> io::Result<Screen> {
    #[expect(
        clippy::disallowed_methods,
        reason = "this module owns the trial's environment reads and passes PATH on to the app, which runs git"
    )]
    let path = std::env::var_os("PATH").unwrap_or_default();
    #[expect(
        clippy::disallowed_methods,
        reason = "this module owns the trial's process effects and runs the app"
    )]
    let mut command = Command::new(binary);
    let output = command
        .args(args)
        .current_dir(app)
        .env_clear()
        .env("PATH", path)
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", home.join("config"))
        .env("XDG_DATA_HOME", home.join("data"))
        .env("XDG_STATE_HOME", home.join("state"))
        .env("XDG_CACHE_HOME", home.join("cache"))
        .stdin(Stdio::null())
        .output()
        .map_err(|error| io::Error::other(format!("cannot run {}: {error}", binary.display())))?;
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    if !output.stderr.is_empty() {
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str("[stderr]\n");
        text.push_str(&String::from_utf8_lossy(&output.stderr));
    }
    Ok(Screen {
        code: output.status.code(),
        output: text,
    })
}
