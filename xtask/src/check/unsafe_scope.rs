//! The unsafe scope check: crumbkit-signal is the only package that may
//! hold unsafe code (ADR-0273).

use std::collections::BTreeMap;

use super::{File, Violation};

#[cfg(test)]
mod tests;

/// The manifest of the one package that may hold unsafe code.
const SIGNAL: &str = "crates/crumbkit-signal/Cargo.toml";

/// Reports the workspace manifest when its `unsafe_code` lint is not
/// `forbid`, each other package manifest that lacks `[lints]` with
/// `workspace = true`, and crumbkit-signal's manifest when its lint tables
/// differ from `[workspace.lints]` beyond `unsafe_code = "deny"` and clippy's
/// `undocumented_unsafe_blocks` and `multiple_unsafe_ops_per_block`.
//
// RUST-10: the check reads the TOML line by line, as a key, `=` and a value
// on one line under a `[table]` header. A table written another way, such
// as `lints.workspace = true` or a value over several lines, reads as
// missing or different and fails the check. A TOML parser replaces this if
// the manifests need those forms.
pub(super) fn check(files: &[File]) -> Vec<Violation> {
    let Some(root) = files.iter().find(|file| file.path == "Cargo.toml") else {
        return Vec::new();
    };
    let workspace_rust = table(&root.contents, "workspace.lints.rust");
    let mut violations = Vec::new();
    if workspace_rust.get("unsafe_code").map(String::as_str) != Some("\"forbid\"") {
        violations.push(violation(
            root,
            "the workspace's `unsafe_code` lint must be `forbid`",
        ));
    }
    for file in files.iter().filter(|file| {
        file.path.ends_with("Cargo.toml")
            && file.contents.lines().any(|line| line.trim() == "[package]")
    }) {
        if file.path == SIGNAL {
            let mut rust = workspace_rust.clone();
            rust.insert("unsafe_code".to_owned(), "\"deny\"".to_owned());
            let mut clippy = table(&root.contents, "workspace.lints.clippy");
            for lint in [
                "undocumented_unsafe_blocks",
                "multiple_unsafe_ops_per_block",
            ] {
                clippy.insert(lint.to_owned(), "\"warn\"".to_owned());
            }
            if table(&file.contents, "lints.rust") != rust
                || table(&file.contents, "lints.clippy") != clippy
            {
                violations.push(violation(
                    file,
                    "crumbkit-signal's lint tables must copy `[workspace.lints]` apart from \
                     `unsafe_code = \"deny\"` and clippy's `undocumented_unsafe_blocks` and \
                     `multiple_unsafe_ops_per_block`",
                ));
            }
        } else if table(&file.contents, "lints")
            .get("workspace")
            .map(String::as_str)
            != Some("true")
        {
            violations.push(violation(
                file,
                "only crumbkit-signal may leave the workspace lints; add `[lints]` with \
                 `workspace = true`",
            ));
        }
    }
    violations
}

/// Returns the violation of `file` with `problem`.
fn violation(file: &File, problem: &'static str) -> Violation {
    Violation::UnsafeScope {
        path: file.path.clone(),
        problem,
    }
}

/// Returns the keys and values under the `[header]` line of `toml`, each
/// value with its spaces removed, skipping blank lines and comments.
fn table(toml: &str, header: &str) -> BTreeMap<String, String> {
    toml.lines()
        .skip_while(|line| line.trim() != format!("[{header}]"))
        .skip(1)
        .take_while(|line| !line.trim_start().starts_with('['))
        .filter_map(|line| line.split_once('='))
        .filter(|(key, _)| !key.trim_start().starts_with('#'))
        .map(|(key, value)| (key.trim().to_owned(), value.split_whitespace().collect()))
        .collect()
}
