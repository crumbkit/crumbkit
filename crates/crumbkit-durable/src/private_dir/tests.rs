use std::fs;
use std::io;
#[cfg(unix)]
use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _, symlink};
use std::path::Path;

use super::private_dir;
#[cfg(unix)]
use super::private_dir_as;
#[cfg(unix)]
use crate::platform::Caller;

/// Writes `text` to `path` in place, as a file that a test sets up.
fn put(path: &Path, text: &str) {
    #[expect(
        clippy::disallowed_methods,
        reason = "the tests write the files that private_dir then finds"
    )]
    fs::write(path, text).unwrap();
}

/// Sets the permission bits of the directory a test made.
#[cfg(unix)]
fn set_mode(path: &Path, mode: u32) {
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

/// Returns the permission bits of the file or directory at `path`.
#[cfg(unix)]
fn mode(path: &Path) -> u32 {
    fs::symlink_metadata(path).unwrap().mode() & 0o7777
}

/// A caller that acts as a user other than this process's user, so every
/// directory a test makes belongs to another user.
#[cfg(unix)]
fn another_user() -> Caller {
    let me = rustix::process::geteuid().as_raw();
    Caller::uid(if me == 4242 { 4243 } else { 4242 })
}

#[test]
fn a_missing_directory_is_made() {
    let dir = tempfile::tempdir().unwrap();
    let private = dir.path().join("sockets");

    private_dir(&private).unwrap();

    assert!(fs::symlink_metadata(&private).unwrap().is_dir());
}

#[cfg(unix)]
#[test]
fn a_made_directory_belongs_to_the_caller_and_gives_others_no_access() {
    let dir = tempfile::tempdir().unwrap();
    let private = dir.path().join("sockets");

    private_dir(&private).unwrap();

    let metadata = fs::symlink_metadata(&private).unwrap();
    assert_eq!(metadata.uid(), rustix::process::geteuid().as_raw());
    assert_eq!(metadata.mode() & 0o077, 0, "mode {:o}", metadata.mode());
}

#[cfg(unix)]
#[test]
fn an_existing_private_directory_passes_and_keeps_what_it_holds() {
    let dir = tempfile::tempdir().unwrap();
    let private = dir.path().join("sockets");
    fs::create_dir(&private).unwrap();
    set_mode(&private, 0o700);
    put(&private.join("held"), "kept");

    private_dir(&private).unwrap();

    assert_eq!(mode(&private), 0o700);
    assert_eq!(fs::read_to_string(private.join("held")).unwrap(), "kept");
}

#[cfg(unix)]
#[test]
fn a_directory_that_others_can_enter_is_refused_and_left_alone() {
    let dir = tempfile::tempdir().unwrap();
    let private = dir.path().join("sockets");
    fs::create_dir(&private).unwrap();
    set_mode(&private, 0o755);

    let error = private_dir(&private).unwrap_err();

    assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
    let message = error.to_string();
    assert!(message.contains(&*private.to_string_lossy()), "{message}");
    assert!(message.contains("0755"), "{message}");
    assert_eq!(mode(&private), 0o755);
}

#[cfg(unix)]
#[test]
fn a_directory_that_only_its_group_can_enter_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let private = dir.path().join("sockets");
    fs::create_dir(&private).unwrap();
    set_mode(&private, 0o710);

    let error = private_dir(&private).unwrap_err();

    assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
    assert_eq!(mode(&private), 0o710);
}

#[cfg(unix)]
#[test]
fn a_directory_that_another_user_owns_is_refused_and_left_alone() {
    let dir = tempfile::tempdir().unwrap();
    let private = dir.path().join("sockets");
    fs::create_dir(&private).unwrap();
    set_mode(&private, 0o700);
    let me = rustix::process::geteuid().as_raw();

    let error = private_dir_as(&private, another_user()).unwrap_err();

    assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
    let message = error.to_string();
    assert!(message.contains(&*private.to_string_lossy()), "{message}");
    assert!(message.contains(&format!("user {me}")), "{message}");
    assert_eq!(mode(&private), 0o700);
}

#[cfg(unix)]
#[test]
fn a_link_planted_at_the_path_is_refused_even_to_a_private_directory() {
    let dir = tempfile::tempdir().unwrap();
    let elsewhere = dir.path().join("elsewhere");
    fs::create_dir(&elsewhere).unwrap();
    set_mode(&elsewhere, 0o700);
    let private = dir.path().join("sockets");
    symlink(&elsewhere, &private).unwrap();

    let error = private_dir(&private).unwrap_err();

    assert_eq!(error.kind(), io::ErrorKind::NotADirectory);
    assert!(error.to_string().contains("symbolic link"), "{error}");
    assert!(
        fs::symlink_metadata(&private)
            .unwrap()
            .file_type()
            .is_symlink()
    );
}

#[cfg(unix)]
#[test]
fn a_link_to_nothing_is_refused_and_makes_no_directory() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("missing");
    let private = dir.path().join("sockets");
    symlink(&missing, &private).unwrap();

    let error = private_dir(&private).unwrap_err();

    assert_eq!(error.kind(), io::ErrorKind::NotADirectory);
    assert!(!missing.exists());
}

#[test]
fn a_file_at_the_path_is_refused_and_left_alone() {
    let dir = tempfile::tempdir().unwrap();
    let private = dir.path().join("sockets");
    put(&private, "a file");

    let error = private_dir(&private).unwrap_err();

    assert_eq!(error.kind(), io::ErrorKind::NotADirectory);
    assert_eq!(fs::read_to_string(&private).unwrap(), "a file");
}

#[test]
fn a_missing_parent_fails_with_not_found_and_is_not_made() {
    let dir = tempfile::tempdir().unwrap();
    let parent = dir.path().join("absent");

    let error = private_dir(&parent.join("sockets")).unwrap_err();

    assert_eq!(error.kind(), io::ErrorKind::NotFound);
    assert!(!parent.exists());
}
