//! Builds the binary that `weigh` measures, `docs` describes and `tool-skill
//! check` checks with cargo, and finds its executable and its package in
//! cargo's JSON build messages.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use crumbkit_process::Capture;

use serde_json::Value;

use crate::bounded::{self, Bounds, Ended};
use crate::error::ToolError;

#[cfg(test)]
mod tests;

/// The most bytes of build messages that `cargo build` may print to standard
/// output. cargo prints one JSON message of about a kilobyte for each
/// compiled crate, so a workspace of many thousand crates stays far below
/// it. A build that prints more is stopped and fails with
/// [`ToolError::BuildOutputLimit`].
const BUILD_OUTPUT_LIMIT: usize = 256 * 1024 * 1024;

/// How long `cargo build` may run. It catches a build that hangs, such as
/// one that waits for another cargo's lock on the build directory, and a
/// cold build of a large workspace stays below it. A build that runs longer
/// is stopped and fails with [`ToolError::BuildTimedOut`].
const BUILD_DEADLINE: Duration = Duration::from_secs(60 * 60);

/// The binary that `cargo build` built: its executable and the directory of
/// its package's manifest.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Built {
    /// The path of the executable.
    pub(crate) executable: PathBuf,
    /// The directory that holds the package's `Cargo.toml`.
    pub(crate) package: PathBuf,
    /// The package's id in cargo's messages and in `cargo metadata`.
    pub(crate) package_id: String,
}

/// Returns the cargo program to run: the path in `CARGO`, which cargo sets
/// when it runs a subcommand such as `cargo crumbkit`, or `cargo` from
/// `PATH` when the variable is unset.
pub(crate) fn program() -> OsString {
    #[expect(
        clippy::disallowed_methods,
        reason = "this module owns weigh's environment read, which finds the cargo that ran it"
    )]
    std::env::var_os("CARGO").unwrap_or_else(|| OsString::from("cargo"))
}

/// Builds the binary target `bin` of the workspace in the current
/// directory with `cargo`, and returns its executable and package.
///
/// cargo runs as `cargo build --workspace --bin <bin> --message-format
/// json`, with the environment of `weigh`. `weigh` captures cargo's
/// standard output, which holds the JSON messages, and cargo's standard
/// error goes to `weigh`'s own, so a person sees cargo's progress lines and
/// compiler errors as with any cargo subcommand. `--workspace` makes cargo
/// look for `bin` in every package of the workspace, so `weigh` finds it
/// from any package's directory.
///
/// # Errors
///
/// Returns [`ToolError::CargoUnavailable`] when `cargo` cannot start,
/// [`ToolError::BuildFailed`] when it exits with a failure,
/// [`ToolError::BuildTimedOut`] when it runs past [`BUILD_DEADLINE`],
/// [`ToolError::BuildOutputLimit`] when it prints more than
/// [`BUILD_OUTPUT_LIMIT`] bytes of messages, and [`ToolError::NoBinary`]
/// when its messages name no executable for `bin`.
pub(crate) fn build(cargo: &OsStr, bin: &str) -> Result<Built, ToolError> {
    build_within(cargo, bin, Bounds::new(BUILD_OUTPUT_LIMIT, BUILD_DEADLINE))
}

/// Builds `bin` as [`build`] does, with the deadline and output limit of
/// `bounds`.
fn build_within(cargo: &OsStr, bin: &str, bounds: Bounds) -> Result<Built, ToolError> {
    #[expect(
        clippy::disallowed_methods,
        reason = "this module owns weigh's cargo process, which crate::bounded runs with a deadline and an output limit"
    )]
    let mut command = Command::new(cargo);
    command.args([
        "build",
        "--workspace",
        "--bin",
        bin,
        "--message-format",
        "json",
    ]);
    let ended = bounded::run(command, Capture::inherit(), bounds).map_err(|error| {
        ToolError::CargoUnavailable {
            cargo: cargo.to_string_lossy().into_owned(),
            error: bounded::io_error(error),
        }
    })?;
    let exited = match ended {
        Ended::Exited(exited) => exited,
        Ended::TimedOut => {
            return Err(ToolError::BuildTimedOut {
                bin: bin.to_owned(),
                seconds: bounded::seconds(bounds.deadline()),
            });
        }
        Ended::OverLimit => {
            return Err(ToolError::BuildOutputLimit {
                bin: bin.to_owned(),
                limit: bounds.output_limit(),
            });
        }
    };
    if !exited.success() {
        return Err(ToolError::BuildFailed {
            bin: bin.to_owned(),
            status: exited.status(),
        });
    }
    built(&exited.stdout, bin).ok_or_else(|| ToolError::NoBinary {
        bin: bin.to_owned(),
    })
}

/// The most bytes that `cargo metadata` may print. Its document grows with
/// the packages and dependency edges of the workspace's lock, about a
/// kilobyte for each package, so a lock of many thousand packages stays far
/// below it. A run that prints more is stopped, and the version of crumbkit
/// stays unknown.
const METADATA_OUTPUT_LIMIT: usize = 256 * 1024 * 1024;

/// How long `cargo metadata` may run. It reads the lock that the build has
/// just used, so it normally ends within seconds; the deadline catches a run
/// that waits for another cargo's lock. A run that takes longer is stopped,
/// and the version of crumbkit stays unknown.
const METADATA_DEADLINE: Duration = Duration::from_secs(10 * 60);

/// Returns the version of the crumbkit that the package `package_id`
/// depends on directly, as `cargo metadata --format-version 1` run with
/// `cargo` in the current directory resolves it, or why it cannot tell.
///
/// # Errors
///
/// Returns a sentence that says why: cargo cannot start, exits with a
/// failure, runs past [`METADATA_DEADLINE`] or prints more than
/// [`METADATA_OUTPUT_LIMIT`] bytes, or [`crumbkit_dependency`] finds no
/// such dependency.
pub(crate) fn crumbkit_version(cargo: &OsStr, package_id: &str) -> Result<String, String> {
    #[expect(
        clippy::disallowed_methods,
        reason = "this module owns cargo crumbkit's cargo processes, which crate::bounded runs with a deadline and an output limit"
    )]
    let mut command = Command::new(cargo);
    command.args(["metadata", "--format-version", "1"]);
    let bounds = Bounds::new(METADATA_OUTPUT_LIMIT, METADATA_DEADLINE);
    let ended = bounded::run(command, Capture::inherit(), bounds).map_err(|error| {
        format!(
            "`cargo metadata` cannot start: {}",
            bounded::io_error(error)
        )
    })?;
    match ended {
        Ended::Exited(exited) if exited.success() => {
            crumbkit_dependency(&exited.stdout, package_id)
        }
        Ended::Exited(exited) => Err(format!(
            "`cargo metadata --format-version 1` exited with {}",
            exited.status()
        )),
        Ended::TimedOut => Err(format!(
            "`cargo metadata --format-version 1` ran longer than {} seconds",
            bounded::seconds(METADATA_DEADLINE)
        )),
        Ended::OverLimit => Err(format!(
            "`cargo metadata --format-version 1` printed more than {METADATA_OUTPUT_LIMIT} bytes"
        )),
    }
}

/// Returns the version of the crumbkit that the package `package_id`
/// depends on directly in `metadata`, the output of `cargo metadata
/// --format-version 1`, or why it has none.
///
/// It follows the resolve graph from the package's node to the dependency
/// whose package is named `crumbkit` with a normal dependency kind, so a
/// renamed dependency counts, and a crumbkit that the lock holds only for
/// another package, a build script or the tests does not.
///
/// # Errors
///
/// Returns a sentence that says why: the metadata is not JSON with a
/// resolve graph, the graph has no node for the package, or the package
/// has no normal dependency on crumbkit.
pub(crate) fn crumbkit_dependency(metadata: &[u8], package_id: &str) -> Result<String, String> {
    let metadata: Value = serde_json::from_slice(metadata)
        .map_err(|error| format!("`cargo metadata` printed no JSON document: {error}"))?;
    let versions: Vec<(&str, &str, &str)> = metadata
        .get("packages")
        .and_then(Value::as_array)
        .map(|packages| {
            packages
                .iter()
                .filter_map(|package| {
                    Some((
                        package.get("id")?.as_str()?,
                        package.get("name")?.as_str()?,
                        package.get("version")?.as_str()?,
                    ))
                })
                .collect()
        })
        .unwrap_or_default();
    let node = metadata
        .pointer("/resolve/nodes")
        .and_then(Value::as_array)
        .and_then(|nodes| {
            nodes
                .iter()
                .find(|node| node.get("id").and_then(Value::as_str) == Some(package_id))
        })
        .ok_or_else(|| format!("`cargo metadata` resolves no package {package_id}"))?;
    let deps = node
        .get("deps")
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice);
    deps.iter()
        .filter(|dep| {
            dep.get("dep_kinds")
                .and_then(Value::as_array)
                .is_some_and(|kinds| {
                    kinds
                        .iter()
                        .any(|kind| kind.get("kind").is_some_and(Value::is_null))
                })
        })
        .filter_map(|dep| dep.get("pkg").and_then(Value::as_str))
        .find_map(|pkg| {
            versions
                .iter()
                .find(|(id, name, _)| *id == pkg && *name == "crumbkit")
                .map(|(_, _, version)| (*version).to_owned())
        })
        .ok_or_else(|| format!("the package {package_id} has no direct dependency on crumbkit"))
}

/// Returns the executable and package of the binary target `bin` from
/// `messages`, cargo's JSON build messages with one message per line, or
/// `None` when no `compiler-artifact` message holds an executable for it.
///
/// A line that is not JSON, or a message of another kind, is skipped,
/// because cargo also prints messages that `weigh` does not need, such as
/// `build-finished`.
fn built(messages: &[u8], bin: &str) -> Option<Built> {
    messages
        .split(|&byte| byte == b'\n')
        .filter_map(|line| serde_json::from_slice::<Value>(line).ok())
        .find_map(|message| artifact(&message, bin))
}

/// Returns the executable and package that one cargo message names, when it
/// is the `compiler-artifact` message of the binary target `bin`.
fn artifact(message: &Value, bin: &str) -> Option<Built> {
    if message.get("reason")?.as_str()? != "compiler-artifact" {
        return None;
    }
    let target = message.get("target")?;
    let is_bin = target
        .get("kind")?
        .as_array()?
        .iter()
        .any(|kind| kind.as_str() == Some("bin"));
    if !is_bin || target.get("name")?.as_str()? != bin {
        return None;
    }
    let executable = PathBuf::from(message.get("executable")?.as_str()?);
    let manifest = Path::new(message.get("manifest_path")?.as_str()?);
    Some(Built {
        executable,
        package: manifest.parent()?.to_path_buf(),
        package_id: message.get("package_id")?.as_str()?.to_owned(),
    })
}
