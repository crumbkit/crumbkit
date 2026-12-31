//! The end-to-end test of `docs`, which writes shelf's reference to a
//! temporary file and compares it with the reference that shelf checks in.
#![cfg_attr(test, allow(clippy::disallowed_methods, reason = "BASE-5: test code"))]

use std::fs;
use std::process::Command;

mod shelf_target;

use shelf_target::TARGET_DIR;

/// The reference that shelf checks in, which its conventions test keeps in
/// step with its help.
const SHELF_REFERENCE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../examples/shelf/docs/commands.md"
);

#[test]
fn docs_writes_the_reference_that_shelf_checks_in_and_names_the_file() {
    let _lock = shelf_target::lock().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("reference").join("commands.md");
    let output = Command::new(env!("CARGO_BIN_EXE_cargo-crumbkit"))
        .args(["crumbkit", "docs", "--bin", "shelf", "--out"])
        .arg(&file)
        .env("CARGO_TERM_QUIET", "true")
        .env("CARGO_TARGET_DIR", TARGET_DIR)
        .output()
        .unwrap();

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        format!(
            "Wrote the reference of 26 commands to {}.\n",
            file.display()
        )
    );
    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        fs::read_to_string(SHELF_REFERENCE).unwrap()
    );
}

#[test]
fn docs_writes_a_bare_output_file_name_in_the_current_directory() {
    let _lock = shelf_target::lock().unwrap();
    // The binary runs in a directory inside the workspace's target
    // directory, so cargo finds the workspace by searching the parents of
    // the current directory when `docs` builds shelf.
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_cargo-crumbkit"))
        .args(["crumbkit", "docs", "--bin", "shelf", "--out", "commands.md"])
        .current_dir(dir.path())
        .env("CARGO_TERM_QUIET", "true")
        .env("CARGO_TARGET_DIR", TARGET_DIR)
        .output()
        .unwrap();

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        fs::read_to_string(dir.path().join("commands.md")).unwrap(),
        fs::read_to_string(SHELF_REFERENCE).unwrap()
    );
}
