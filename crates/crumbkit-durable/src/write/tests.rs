use std::convert::Infallible;
use std::fs;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use super::{
    Failed, Mode, WriteError, WriteStep, directory, replace, write_atomically,
    write_atomically_with,
};
use crate::platform::Caller;

/// Returns the names in `directory`, sorted.
fn names(directory: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// Returns the path of temporary name `n` for `target`, spelled out here
/// so the tests also check the name that the docs promise.
fn temporary(target: &Path, n: u32) -> PathBuf {
    let name = target.file_name().unwrap().to_str().unwrap();
    target.with_file_name(format!(".{name}.{}.{n}.tmp", std::process::id()))
}

/// Writes `text` to `path` in place, as a file that a test sets up.
fn put(path: &Path, text: impl AsRef<[u8]>) {
    #[expect(
        clippy::disallowed_methods,
        reason = "the tests write the files that write_atomically then finds"
    )]
    fs::write(path, text).unwrap();
}

#[test]
fn write_atomically_replaces_the_file_and_leaves_no_temporary_file() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("notes.txt");
    put(&target, "old");

    write_atomically(&target, b"new", Mode::Umask).unwrap();

    assert_eq!(fs::read(&target).unwrap(), b"new");
    assert_eq!(names(dir.path()), ["notes.txt"]);
}

#[test]
fn a_reader_sees_the_old_bytes_or_the_new_bytes_while_another_thread_replaces_the_file() {
    const SIZE: usize = 64 * 1024;
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("state");
    write_atomically(&target, &vec![0; SIZE], Mode::Umask).unwrap();
    let done = AtomicBool::new(false);

    thread::scope(|scope| {
        scope.spawn(|| {
            for round in 1..=100_u8 {
                write_atomically(&target, &vec![round; SIZE], Mode::Umask).unwrap();
            }
            done.store(true, Ordering::SeqCst);
        });
        while !done.load(Ordering::SeqCst) {
            let bytes = fs::read(&target).unwrap();
            assert_eq!(bytes.len(), SIZE);
            assert!(
                bytes.iter().all(|byte| *byte == bytes[0]),
                "a read mixed two versions"
            );
        }
    });

    assert_eq!(fs::read(&target).unwrap(), vec![100; SIZE]);
}

#[test]
fn a_taken_temporary_name_is_skipped_and_the_file_there_is_left_unchanged() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("notes.txt");
    let taken = temporary(&target, 0);
    put(&taken, "left by a crash");

    write_atomically(&target, b"new", Mode::Umask).unwrap();

    assert_eq!(fs::read(&target).unwrap(), b"new");
    assert_eq!(fs::read(&taken).unwrap(), b"left by a crash");
    assert!(!temporary(&target, 1).exists());
}

#[test]
fn two_threads_that_write_one_target_at_once_both_succeed_and_the_target_holds_one_of_their_texts()
{
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("notes.txt");

    thread::scope(|scope| {
        let first = scope.spawn(|| write_atomically(&target, b"first", Mode::Umask));
        let second = scope.spawn(|| write_atomically(&target, b"second", Mode::Umask));
        first.join().unwrap().unwrap();
        second.join().unwrap().unwrap();
    });

    let text = fs::read(&target).unwrap();
    assert!(text == b"first" || text == b"second");
    assert_eq!(names(dir.path()), ["notes.txt"]);
}

#[cfg(unix)]
#[test]
fn a_symbolic_link_at_the_temporary_name_is_never_followed() {
    let dir = tempfile::tempdir().unwrap();
    let victim = dir.path().join("victim");
    put(&victim, "victim");
    let target = dir.path().join("notes.txt");
    let link = temporary(&target, 0);
    std::os::unix::fs::symlink(&victim, &link).unwrap();

    write_atomically(&target, b"new", Mode::Umask).unwrap();

    assert_eq!(fs::read(&victim).unwrap(), b"victim");
    assert_eq!(fs::read_link(&link).unwrap(), victim);
    assert_eq!(fs::read(&target).unwrap(), b"new");
}

#[cfg(unix)]
#[test]
fn a_symbolic_link_at_the_target_is_replaced_and_the_file_it_leads_to_is_left_unchanged() {
    let dir = tempfile::tempdir().unwrap();
    let victim = dir.path().join("victim");
    put(&victim, "victim");
    let target = dir.path().join("notes.txt");
    std::os::unix::fs::symlink(&victim, &target).unwrap();

    write_atomically(&target, b"new", Mode::Umask).unwrap();

    assert!(fs::symlink_metadata(&target).unwrap().file_type().is_file());
    assert_eq!(fs::read(&target).unwrap(), b"new");
    assert_eq!(fs::read(&victim).unwrap(), b"victim");
}

#[cfg(unix)]
#[test]
fn a_private_file_has_mode_0600_and_a_umask_file_has_the_mode_the_umask_allows() {
    use std::os::unix::fs::PermissionsExt as _;

    let dir = tempfile::tempdir().unwrap();
    let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
    // std creates a file with 0666 less the umask, so this file shows what
    // the umask allows without reading the umask, which only a call that
    // also changes it can do.
    let reference = dir.path().join("reference");
    put(&reference, "");
    let private = dir.path().join("private");
    let shared = dir.path().join("shared");

    write_atomically(&private, b"key", Mode::Private).unwrap();
    write_atomically(&shared, b"text", Mode::Umask).unwrap();

    assert_eq!(mode(&private), 0o600);
    assert_eq!(mode(&shared), mode(&reference));
}

#[test]
fn a_failed_rename_leaves_the_target_unchanged_and_removes_the_temporary_file() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("notes");
    fs::create_dir(&target).unwrap();
    put(&target.join("inside"), "kept");

    let error = write_atomically(&target, b"new", Mode::Umask).unwrap_err();

    assert_eq!(error.step, WriteStep::Rename);
    assert_eq!(error.path, target);
    assert_eq!(fs::read(target.join("inside")).unwrap(), b"kept");
    assert_eq!(names(dir.path()), ["notes"]);
}

#[test]
fn a_path_without_a_file_name_is_refused_before_anything_is_written() {
    let dir = tempfile::tempdir().unwrap();
    let inner = dir.path().join("inner");
    fs::create_dir(&inner).unwrap();
    let target = inner.join("..");

    let error = write_atomically(&target, b"new", Mode::Umask).unwrap_err();

    assert_eq!(error.step, WriteStep::Create);
    assert_eq!(error.source.kind(), io::ErrorKind::InvalidInput);
    assert_eq!(names(dir.path()), ["inner"]);
    assert_eq!(names(&inner), Vec::<String>::new());
}

#[test]
fn a_missing_directory_fails_at_create_and_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("missing").join("notes.txt");

    let error = write_atomically(&target, b"new", Mode::Umask).unwrap_err();

    assert_eq!(error.step, WriteStep::Create);
    assert_eq!(error.source.kind(), io::ErrorKind::NotFound);
    assert_eq!(names(dir.path()), Vec::<String>::new());
}

#[test]
fn the_directory_of_a_bare_file_name_is_the_current_directory() {
    assert_eq!(directory(Path::new("commands.md")), Path::new("."));
    assert_eq!(directory(Path::new("docs/commands.md")), Path::new("docs"));
    assert_eq!(directory(Path::new("/commands.md")), Path::new("/"));
}

#[test]
fn sixteen_taken_names_fail_with_already_exists_and_write_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("notes.txt");
    for n in 0..16 {
        put(&temporary(&target, n), format!("left {n}"));
    }

    let error = write_atomically(&target, b"new", Mode::Umask).unwrap_err();

    assert_eq!(error.step, WriteStep::Create);
    assert_eq!(error.source.kind(), io::ErrorKind::AlreadyExists);
    assert!(!target.exists());
    assert!(!temporary(&target, 16).exists());
    for n in 0..16 {
        assert_eq!(
            fs::read(temporary(&target, n)).unwrap(),
            format!("left {n}").as_bytes()
        );
    }
}

// The errno values are the ones Linux and macOS give EINVAL, ENOTSUP and
// EIO. No file system in CI returns the first two from a directory sync,
// so the rule is tested on the errors themselves.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn a_directory_sync_that_fails_with_einval_or_enotsup_counts_as_done_and_one_with_eio_fails() {
    const EINVAL: i32 = 22;
    #[cfg(target_os = "linux")]
    const ENOTSUP: i32 = 95;
    #[cfg(target_os = "macos")]
    const ENOTSUP: i32 = 45;
    const EIO: i32 = 5;
    let sync = |errno| super::directory_sync_settles(Err(io::Error::from_raw_os_error(errno)));

    assert!(sync(EINVAL).is_ok());
    assert!(sync(ENOTSUP).is_ok());
    assert_eq!(sync(EIO).unwrap_err().raw_os_error(), Some(EIO));
}

/// Calls `replace` on an existing target and on an absent one, with a
/// populate step that writes `written` bytes of the new bytes and then
/// fails at `step` with an injected error. It asserts that the failure
/// leaves each target as it was and leaves no temporary file.
fn assert_populate_failure_leaves_no_trace(step: WriteStep, written: usize) {
    let dir = tempfile::tempdir().unwrap();
    let old = dir.path().join("old");
    let absent = dir.path().join("absent");
    put(&old, "kept");
    let bytes = b"new bytes";

    for target in [&old, &absent] {
        let failed = replace(target, Mode::Umask, Caller::current(), |file| {
            file.write_all(&bytes[..written]).unwrap();
            Err::<(), _>(Failed::<Infallible>::Step(
                step,
                io::Error::other("injected"),
            ))
        })
        .unwrap_err();
        let Err(error) = failed.at(target);

        assert_eq!(error.step, step);
        assert_eq!(error.path, *target);
        assert_eq!(error.source.to_string(), "injected");
    }
    assert_eq!(fs::read(&old).unwrap(), b"kept");
    assert_eq!(names(dir.path()), ["old"]);
}

#[test]
fn a_failed_write_leaves_the_target_unchanged_and_removes_the_temporary_file() {
    assert_populate_failure_leaves_no_trace(WriteStep::Write, 4);
}

#[test]
fn a_failed_sync_leaves_the_target_unchanged_and_removes_the_temporary_file() {
    assert_populate_failure_leaves_no_trace(WriteStep::Sync, b"new bytes".len());
}

/// Returns the permission bits of the file at `path`, with the set-user-id,
/// set-group-id and sticky bits, read without following a link.
#[cfg(unix)]
fn mode_bits(path: &Path) -> u32 {
    use std::os::unix::fs::PermissionsExt as _;

    fs::symlink_metadata(path).unwrap().permissions().mode() & 0o7777
}

/// Sets the permission bits of the file at `path` to `bits` exactly.
#[cfg(unix)]
fn chmod(path: &Path, bits: u32) {
    use std::os::unix::fs::PermissionsExt as _;

    fs::set_permissions(path, fs::Permissions::from_mode(bits)).unwrap();
}

/// Returns the bits that a file created with `bits` gets under the
/// process's umask, by creating one, because only a call that also changes
/// the umask can read it.
#[cfg(unix)]
fn under_umask(dir: &Path, bits: u32) -> u32 {
    use std::os::unix::fs::OpenOptionsExt as _;

    let reference = dir.join(format!("reference-{bits:o}"));
    #[expect(
        clippy::disallowed_methods,
        reason = "the tests create a file to learn what the umask leaves"
    )]
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(bits)
        .open(&reference)
        .unwrap();
    let found = mode_bits(&reference);
    #[expect(
        clippy::disallowed_methods,
        reason = "the tests remove the file they created to learn the umask"
    )]
    fs::remove_file(&reference).unwrap();
    found
}

#[cfg(unix)]
#[test]
fn keep_gives_the_new_file_the_old_files_permission_bits_whatever_the_umask() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("notes.txt");
    for bits in [0o600, 0o640, 0o662, 0o700, 0o755, 0o777, 0o400] {
        put(&target, "old");
        chmod(&target, bits);

        write_atomically(&target, b"new", Mode::Keep).unwrap();

        assert_eq!(fs::read(&target).unwrap(), b"new");
        assert_eq!(mode_bits(&target), bits, "kept {bits:o}");
        chmod(&target, 0o600);
    }
    assert_eq!(names(dir.path()), ["notes.txt"]);
}

#[cfg(unix)]
#[test]
fn keep_drops_the_set_user_id_and_sticky_bits_of_the_old_file() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("tool");
    for bits in [0o4755, 0o1755] {
        put(&target, "old");
        chmod(&target, bits);
        assert_eq!(mode_bits(&target), bits, "the old file holds {bits:o}");

        write_atomically(&target, b"new", Mode::Keep).unwrap();

        assert_eq!(mode_bits(&target), 0o755, "kept {bits:o} as 755");
    }
}

#[cfg(unix)]
#[test]
fn keep_gives_a_new_file_the_mode_the_umask_allows() {
    let dir = tempfile::tempdir().unwrap();
    let expected = under_umask(dir.path(), 0o666);
    let target = dir.path().join("notes.txt");

    write_atomically(&target, b"new", Mode::Keep).unwrap();

    assert_eq!(mode_bits(&target), expected);
}

#[cfg(unix)]
#[test]
fn keep_gives_the_file_that_replaces_a_symbolic_link_the_mode_the_umask_allows_and_leaves_the_linked_file_alone()
 {
    let dir = tempfile::tempdir().unwrap();
    let expected = under_umask(dir.path(), 0o666);
    // A bit pattern no umask leaves of 0666, so the test fails if the link's
    // file lends its bits.
    let linked_bits = 0o701;
    let victim = dir.path().join("victim");
    put(&victim, "victim");
    chmod(&victim, linked_bits);
    let target = dir.path().join("notes.txt");
    std::os::unix::fs::symlink(&victim, &target).unwrap();

    write_atomically(&target, b"new", Mode::Keep).unwrap();

    assert!(fs::symlink_metadata(&target).unwrap().file_type().is_file());
    assert_eq!(mode_bits(&target), expected);
    assert_eq!(fs::read(&victim).unwrap(), b"victim");
    assert_eq!(mode_bits(&victim), linked_bits);
}

#[cfg(unix)]
#[test]
fn executable_gives_the_file_0777_less_the_umask_and_never_the_old_files_bits() {
    let dir = tempfile::tempdir().unwrap();
    let expected = under_umask(dir.path(), 0o777);
    let absent = dir.path().join("new-tool");
    let old = dir.path().join("old-tool");
    put(&old, "old");
    chmod(&old, 0o600);

    write_atomically(&absent, b"#!/bin/sh\n", Mode::Executable).unwrap();
    write_atomically(&old, b"#!/bin/sh\n", Mode::Executable).unwrap();

    assert_eq!(mode_bits(&absent), expected);
    assert_eq!(mode_bits(&old), expected);
    assert_eq!(fs::read(&old).unwrap(), b"#!/bin/sh\n");
}

#[test]
fn keep_and_executable_replace_the_file_and_leave_no_temporary_file() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("notes.txt");
    put(&target, "old");

    write_atomically(&target, b"kept", Mode::Keep).unwrap();
    assert_eq!(fs::read(&target).unwrap(), b"kept");
    write_atomically(&target, b"run", Mode::Executable).unwrap();

    assert_eq!(fs::read(&target).unwrap(), b"run");
    assert_eq!(names(dir.path()), ["notes.txt"]);
}

#[test]
fn keep_in_a_missing_directory_fails_at_create_and_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("missing").join("notes.txt");

    let error = write_atomically(&target, b"new", Mode::Keep).unwrap_err();

    assert_eq!(error.step, WriteStep::Create);
    assert_eq!(error.source.kind(), io::ErrorKind::NotFound);
    assert_eq!(names(dir.path()), Vec::<String>::new());
}

#[cfg(unix)]
#[test]
fn keep_gives_a_file_that_another_user_owns_its_bits_less_the_umask() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("notes.txt");
    // The test cannot make another user's file without root, so the write
    // acts as a user other than the file's owner.
    let other = Caller::uid(rustix::process::geteuid().as_raw() + 1);
    for bits in [0o666, 0o640, 0o600] {
        let expected = under_umask(dir.path(), bits);
        put(&target, "planted");
        chmod(&target, bits);

        replace(&target, Mode::Keep, other, |file| {
            file.write_all(b"new")
                .map_err(|e| Failed::<Infallible>::Step(WriteStep::Write, e))
        })
        .unwrap();

        assert_eq!(fs::read(&target).unwrap(), b"new");
        assert_eq!(mode_bits(&target), expected, "planted {bits:o}");
    }
}

/// A caller's own error, as a tool that streams into the temporary file
/// defines one: its reader's failure, or a step of the write.
#[derive(Debug)]
enum CallerError {
    Read(io::Error),
    Write(WriteError),
}

impl From<WriteError> for CallerError {
    fn from(error: WriteError) -> Self {
        Self::Write(error)
    }
}

#[test]
fn write_atomically_with_streams_the_bytes_that_fill_writes_and_returns_its_value() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("archive");
    put(&target, "old");
    let chunks: Vec<Vec<u8>> = (0..64_u8).map(|n| vec![n; 4096]).collect();

    let written = write_atomically_with(&target, Mode::Umask, |file| {
        let mut count = 0;
        for chunk in &chunks {
            file.write_all(chunk)?;
            count += chunk.len();
        }
        Ok::<_, io::Error>(count)
    })
    .unwrap();

    assert_eq!(written, 64 * 4096);
    assert_eq!(fs::read(&target).unwrap(), chunks.concat());
    assert_eq!(names(dir.path()), ["archive"]);
}

#[test]
fn a_fill_that_fails_returns_its_own_error_and_leaves_the_target_unchanged_and_no_temporary_file() {
    let dir = tempfile::tempdir().unwrap();
    let old = dir.path().join("old");
    let absent = dir.path().join("absent");
    put(&old, "kept");

    for target in [&old, &absent] {
        let error = write_atomically_with(target, Mode::Umask, |file| {
            file.write_all(b"part of the new")
                .map_err(CallerError::Read)?;
            Err::<(), _>(CallerError::Read(io::Error::other("the source failed")))
        })
        .unwrap_err();

        let CallerError::Read(source) = error else {
            panic!("expected the fill's own error, got {error:?}");
        };
        assert_eq!(source.to_string(), "the source failed");
    }
    assert_eq!(fs::read(&old).unwrap(), b"kept");
    assert_eq!(names(dir.path()), ["old"]);
}

#[test]
fn an_io_error_from_fill_comes_back_as_it_was_and_not_as_a_write_error() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("notes.txt");

    let error = write_atomically_with(&target, Mode::Umask, |_file| {
        Err::<(), _>(io::Error::new(io::ErrorKind::BrokenPipe, "the pipe closed"))
    })
    .unwrap_err();

    assert_eq!(error.kind(), io::ErrorKind::BrokenPipe);
    assert!(
        error
            .get_ref()
            .unwrap()
            .downcast_ref::<WriteError>()
            .is_none()
    );
    assert_eq!(names(dir.path()), Vec::<String>::new());
}

#[test]
fn a_step_that_fails_after_fill_reaches_the_caller_as_a_write_error_through_from() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("notes");
    fs::create_dir(&target).unwrap();
    put(&target.join("inside"), "kept");

    let error = write_atomically_with(&target, Mode::Umask, |file| {
        file.write_all(b"new").map_err(CallerError::Read)
    })
    .unwrap_err();

    let CallerError::Write(error) = error else {
        panic!("expected a write error, got {error:?}");
    };
    assert_eq!(error.step, WriteStep::Rename);
    assert_eq!(error.path, target);
    assert_eq!(fs::read(target.join("inside")).unwrap(), b"kept");
    assert_eq!(names(dir.path()), ["notes"]);
}

#[test]
fn a_write_that_cannot_create_its_temporary_file_never_calls_fill() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("missing").join("notes.txt");
    let mut called = false;

    let error = write_atomically_with(&target, Mode::Umask, |_file| {
        called = true;
        Ok::<_, CallerError>(())
    })
    .unwrap_err();

    let CallerError::Write(error) = error else {
        panic!("expected a write error, got {error:?}");
    };
    assert_eq!(error.step, WriteStep::Create);
    assert_eq!(error.source.kind(), io::ErrorKind::NotFound);
    assert!(!called);
}

#[cfg(unix)]
#[test]
fn write_atomically_with_gives_the_file_the_bits_of_its_mode() {
    let dir = tempfile::tempdir().unwrap();
    let kept = dir.path().join("kept");
    put(&kept, "old");
    chmod(&kept, 0o640);
    let private = dir.path().join("private");
    let fill = |file: &mut fs::File| file.write_all(b"new");

    write_atomically_with(&kept, Mode::Keep, fill).unwrap();
    write_atomically_with(&private, Mode::Private, fill).unwrap();

    assert_eq!(mode_bits(&kept), 0o640);
    assert_eq!(mode_bits(&private), 0o600);
    assert_eq!(fs::read(&kept).unwrap(), b"new");
}

#[cfg(unix)]
#[test]
fn write_atomically_with_replaces_a_symbolic_link_at_the_target_and_never_follows_it() {
    let dir = tempfile::tempdir().unwrap();
    let victim = dir.path().join("victim");
    put(&victim, "victim");
    let target = dir.path().join("notes.txt");
    std::os::unix::fs::symlink(&victim, &target).unwrap();

    write_atomically_with(&target, Mode::Umask, |file| file.write_all(b"new")).unwrap();

    assert!(fs::symlink_metadata(&target).unwrap().file_type().is_file());
    assert_eq!(fs::read(&target).unwrap(), b"new");
    assert_eq!(fs::read(&victim).unwrap(), b"victim");
}
