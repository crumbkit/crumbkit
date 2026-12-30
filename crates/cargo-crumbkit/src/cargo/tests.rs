//! Tests for building the binary with cargo.

use std::ffi::OsStr;
use std::path::PathBuf;

use crumbkit::{Failure as _, Spelling};

#[cfg(unix)]
use super::build_within;
use super::{Built, build, built, crumbkit_dependency};

/// cargo's messages for a build of shelf: a library artifact, the binary's
/// artifact and the closing message.
const MESSAGES: &str = r#"{"reason":"compiler-artifact","manifest_path":"/work/crates/crumbkit/Cargo.toml","target":{"kind":["lib"],"name":"crumbkit"},"executable":null}
not JSON
{"reason":"compiler-artifact","package_id":"path+file:///work/examples/shelf#0.1.0","manifest_path":"/work/examples/shelf/Cargo.toml","target":{"kind":["bin"],"name":"shelf"},"executable":"/work/target/debug/shelf"}
{"reason":"build-finished","success":true}
"#;

#[test]
fn the_binary_s_artifact_message_gives_its_executable_and_its_package_directory() {
    assert_eq!(
        built(MESSAGES.as_bytes(), "shelf"),
        Some(Built {
            executable: PathBuf::from("/work/target/debug/shelf"),
            package: PathBuf::from("/work/examples/shelf"),
            package_id: "path+file:///work/examples/shelf#0.1.0".to_owned(),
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
    let message = r#"{"reason":"compiler-artifact","package_id":"path+file:///work/examples/shelf#0.1.0","manifest_path":"/work/examples/shelf/Cargo.toml","target":{"kind":["bin"],"name":"shelf"},"executable":"/work/target/debug/shelf"}"#;
    let cargo = fake_cargo(dir.path(), &format!("echo '{message}'"));

    let built = build(cargo.as_os_str(), "shelf").unwrap();

    assert_eq!(built.executable, PathBuf::from("/work/target/debug/shelf"));
}

/// The `cargo metadata` output of a workspace whose lock holds two
/// crumbkits: `atlas` depends on crumbkit 0.10.0 directly under the name
/// `ck`, and on crumbkit 0.6.17 through `deadband`, and only as a
/// dev-dependency on crumbkit 0.11.0.
const METADATA: &str = r#"{"packages":[
{"id":"path+file:///w/atlas#0.1.0","name":"atlas","version":"0.1.0"},
{"id":"registry+https://github.com/rust-lang/crates.io-index#crumbkit@0.10.0","name":"crumbkit","version":"0.10.0"},
{"id":"registry+https://github.com/rust-lang/crates.io-index#crumbkit@0.6.17","name":"crumbkit","version":"0.6.17"},
{"id":"registry+https://github.com/rust-lang/crates.io-index#crumbkit@0.11.0","name":"crumbkit","version":"0.11.0"},
{"id":"registry+https://github.com/rust-lang/crates.io-index#deadband@0.4.0","name":"deadband","version":"0.4.0"}],
"resolve":{"nodes":[
{"id":"path+file:///w/atlas#0.1.0","deps":[
{"name":"deadband","pkg":"registry+https://github.com/rust-lang/crates.io-index#deadband@0.4.0","dep_kinds":[{"kind":null,"target":null}]},
{"name":"crumbkit","pkg":"registry+https://github.com/rust-lang/crates.io-index#crumbkit@0.11.0","dep_kinds":[{"kind":"dev","target":null}]},
{"name":"ck","pkg":"registry+https://github.com/rust-lang/crates.io-index#crumbkit@0.10.0","dep_kinds":[{"kind":null,"target":null}]}]},
{"id":"registry+https://github.com/rust-lang/crates.io-index#deadband@0.4.0","deps":[
{"name":"crumbkit","pkg":"registry+https://github.com/rust-lang/crates.io-index#crumbkit@0.6.17","dep_kinds":[{"kind":null,"target":null}]}]}]}}"#;

#[test]
fn the_crumbkit_of_a_binary_is_its_package_s_direct_normal_dependency_by_package_name() {
    assert_eq!(
        crumbkit_dependency(METADATA.as_bytes(), "path+file:///w/atlas#0.1.0"),
        Ok("0.10.0".to_owned())
    );
}

#[test]
fn a_package_that_the_resolve_graph_lacks_gives_why() {
    let error = crumbkit_dependency(METADATA.as_bytes(), "path+file:///w/other#0.1.0").unwrap_err();

    assert!(error.contains("path+file:///w/other#0.1.0"), "{error}");
}

#[test]
fn a_package_whose_crumbkits_are_only_dev_and_build_dependencies_gives_why() {
    let metadata = METADATA.replace(
        r#""kind":null,"target":null}]}]},"#,
        r#""kind":"build","target":null}]}]},"#,
    );

    let error = crumbkit_dependency(metadata.as_bytes(), "path+file:///w/atlas#0.1.0").unwrap_err();

    assert!(
        error.contains("no direct dependency on crumbkit"),
        "{error}"
    );
}

#[test]
fn metadata_that_is_not_json_gives_why() {
    assert!(crumbkit_dependency(b"not json", "x").is_err());
}
