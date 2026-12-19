//! Tests for the unsafe scope check.

use super::check;
use crate::check::{File, Violation};

/// The workspace manifest, whose lints forbid unsafe code.
const ROOT: &str = "[workspace.lints.rust]\nunsafe_code = \"forbid\"\nmissing_docs = \"warn\"\n\n\
                    [workspace.lints.clippy]\n# A note.\npanic = \"warn\"\n";

/// A package that inherits the workspace lints.
const PACKAGE: &str = "[package]\nname = \"crumbkit\"\n\n[lints]\nworkspace = true\n";

/// crumbkit-signal's manifest, with the three entries that may differ.
const SIGNAL: &str = "[package]\nname = \"crumbkit-signal\"\n\n[lints.rust]\n\
                      unsafe_code = \"deny\"\nmissing_docs = \"warn\"\n\n[lints.clippy]\n\
                      panic = \"warn\"\nundocumented_unsafe_blocks = \"warn\"\n\
                      multiple_unsafe_ops_per_block = \"warn\"\n";

/// Returns the three manifests with `root`, `package` and `signal` as their
/// text.
fn manifests(root: &str, package: &str, signal: &str) -> Vec<File> {
    [
        ("Cargo.toml", root),
        ("crates/crumbkit/Cargo.toml", package),
        ("crates/crumbkit-signal/Cargo.toml", signal),
    ]
    .map(|(path, contents)| File {
        path: path.to_owned(),
        contents: contents.to_owned(),
    })
    .into()
}

/// Returns the paths of the violations that the check reports.
fn reported(files: &[File]) -> Vec<String> {
    check(files)
        .into_iter()
        .map(|violation| match violation {
            Violation::UnsafeScope { path, .. } => path,
            other => panic!("unexpected violation {other:?}"),
        })
        .collect()
}

#[test]
fn a_workspace_that_forbids_unsafe_code_and_whose_packages_inherit_its_lints_passes() {
    assert_eq!(
        reported(&manifests(ROOT, PACKAGE, SIGNAL)),
        Vec::<String>::new()
    );
}

#[test]
fn a_workspace_whose_unsafe_code_lint_is_not_forbid_fails() {
    let root = ROOT.replace("\"forbid\"", "\"deny\"");

    assert_eq!(reported(&manifests(&root, PACKAGE, SIGNAL)), ["Cargo.toml"]);
}

#[test]
fn a_package_other_than_crumbkit_signal_without_the_workspace_lints_fails() {
    let package = PACKAGE.replace("workspace = true", "");

    assert_eq!(
        reported(&manifests(ROOT, &package, SIGNAL)),
        ["crates/crumbkit/Cargo.toml"]
    );
}

#[test]
fn crumbkit_signal_lint_tables_that_differ_beyond_the_three_entries_fail() {
    let dropped = SIGNAL.replace("missing_docs = \"warn\"\n", "");
    let added = SIGNAL.replace("panic = \"warn\"", "panic = \"allow\"");

    for signal in [dropped, added] {
        assert_eq!(
            reported(&manifests(ROOT, PACKAGE, &signal)),
            ["crates/crumbkit-signal/Cargo.toml"]
        );
    }
}
