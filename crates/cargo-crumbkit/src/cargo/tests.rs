//! Tests for building the binary with cargo.

use std::ffi::OsStr;
use std::path::PathBuf;

use crumbkit::{Failure as _, Spelling};

#[cfg(unix)]
use super::build_within;
use super::{Built, build, built};

/// cargo's messages for a build of shelf: a library artifact, the binary's
/// artifact and the closing message.
const MESSAGES: &str = r#"{"reason":"compiler-artifact","manifest_path":"/work/crates/crumbkit/Cargo.toml","target":{"kind":["lib"],"name":"crumbkit"},"executable":null}
not JSON
{"reason":"compiler-artifact","manifest_path":"/work/examples/shelf/Cargo.toml","target":{"kind":["bin"],"name":"shelf"},"executable":"/work/target/debug/shelf"}
{"reason":"build-finished","success":true}
"#;

#[test]
fn the_binary_s_artifact_message_gives_its_executable_and_its_package_directory() {
    assert_eq!(
        built(MESSAGES.as_bytes(), "shelf"),
        Some(Built {
            executable: PathBuf::from("/work/target/debug/shelf"),
            package: PathBuf::from("/work/examples/shelf"),
        })
    );
}

#[test]
fn messages_without_an_executable_for_the_binary_give_none() {
    assert_eq!(built(MESSAGES.as_bytes(), "crumbkit"), None);
    assert_eq!(built(MESSAGES.as_bytes(), "atlas"), None);
}

#[test]
fn a_cargo_that_cannot_start_fails_with_cargo_unavailable() {
    let error = build(OsStr::new("/nonexistent/cargo"), "shelf").unwrap_err();

    assert_eq!(
        Spelling::COLONS.spell(error.code()),
        "crumbkit::tool::cargo_unavailable"
    );
}

/// Writes an executable script called `cargo` with the body `body` into
/// `dir`, and returns its path.
#[cfg(unix)]
fn fake_cargo(dir: &std::path::Path, body: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt as _;

    let path = dir.join("cargo");
    #[expect(
        clippy::disallowed_methods,
        reason = "the test writes the script that stands for cargo"
    )]
    std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}

// The test writes a shell script, which Windows cannot run.
#[cfg(unix)]
#[test]
fn a_cargo_that_never_exits_is_stopped_at_the_deadline_and_fails_with_build_timed_out() {
    let dir = tempfile::tempdir().unwrap();
    let cargo = fake_cargo(dir.path(), "exec /bin/sleep 30");
    let started = std::time::Instant::now();

    let error = build_within(
        cargo.as_os_str(),
        "shelf",
        crate::bounded::Bounds::new(1024, std::time::Duration::from_millis(200)),
    )
    .unwrap_err();

    assert_eq!(
        Spelling::COLONS.spell(error.code()),
        "crumbkit::tool::build_timed_out"
    );
    assert!(started.elapsed() < std::time::Duration::from_secs(20));
}

// The test writes a shell script, which Windows cannot run.
#[cfg(unix)]
#[test]
fn a_cargo_that_prints_past_the_limit_is_stopped_and_fails_with_build_output_limit() {
    let dir = tempfile::tempdir().unwrap();
    let cargo = fake_cargo(
        dir.path(),
        "while :; do echo '{\"reason\":\"compiler-message\"}'; done",
    );

    let error = build_within(
        cargo.as_os_str(),
        "shelf",
        crate::bounded::Bounds::new(1000, std::time::Duration::from_secs(30)),
    )
    .unwrap_err();

    assert_eq!(
        Spelling::COLONS.spell(error.code()),
        "crumbkit::tool::build_output_limit"
    );
    assert_eq!(
        error.to_string(),
        "`cargo build --workspace --bin shelf` printed more than 1000 bytes of build messages, so cargo crumbkit stopped it"
    );
}

// The test writes a shell script, which Windows cannot run.
#[cfg(unix)]
#[test]
fn a_cargo_that_prints_the_binary_s_message_and_exits_gives_its_executable() {
    let dir = tempfile::tempdir().unwrap();
    let message = r#"{"reason":"compiler-artifact","manifest_path":"/work/examples/shelf/Cargo.toml","target":{"kind":["bin"],"name":"shelf"},"executable":"/work/target/debug/shelf"}"#;
    let cargo = fake_cargo(dir.path(), &format!("echo '{message}'"));

    let built = build(cargo.as_os_str(), "shelf").unwrap();

    assert_eq!(built.executable, PathBuf::from("/work/target/debug/shelf"));
}
