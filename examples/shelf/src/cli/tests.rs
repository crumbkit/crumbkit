//! Tests for shelf's command-line grammar.

use clap::CommandFactory as _;

use super::{Cli, TOOL};

#[test]
fn the_command_tree_with_shelf_s_tool_applied_passes_clap_debug_assertions() {
    crumbkit::help::extend(Cli::command(), &TOOL).debug_assert();
}

// A test build uses a profile whose `PROFILE` is `debug`, so build.rs runs
// no git and a new commit rebuilds nothing (BASE-60). `cargo test --release`
// builds with debug assertions off and skips this test.
#[cfg(debug_assertions)]
#[test]
fn a_test_build_prints_the_package_version_without_a_commit() {
    let version = Cli::command().render_version();

    assert_eq!(
        version.trim_end(),
        concat!("shelf ", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn the_version_is_the_package_version_with_optional_git_metadata() {
    let version = Cli::command().render_version();
    let version = version.trim_end();

    let metadata = version
        .strip_prefix(concat!("shelf ", env!("CARGO_PKG_VERSION")))
        .unwrap();
    if metadata.is_empty() {
        return;
    }
    let commit = metadata.strip_prefix("+git-").unwrap();
    let commit = commit.strip_suffix(".dirty").unwrap_or(commit);
    assert_eq!(commit.len(), 12, "{version}");
    assert!(
        commit.bytes().all(|byte| byte.is_ascii_hexdigit()),
        "{version}"
    );
}
