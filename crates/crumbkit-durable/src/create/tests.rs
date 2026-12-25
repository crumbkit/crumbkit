use std::convert::Infallible;
use std::fs;
use std::io::{self, Write as _};
use std::path::Path;
use std::sync::Barrier;
use std::thread;

use super::{create, create_atomically};
use crate::write::Failed;
use crate::{Mode, WriteStep};

/// Returns the names in `directory`, sorted.
fn names(directory: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// Writes `text` to `path` in place, as a file that a test sets up.
fn put(path: &Path, text: impl AsRef<[u8]>) {
    #[expect(
        clippy::disallowed_methods,
        reason = "the tests write the files that create_atomically then finds"
    )]
    fs::write(path, text).unwrap();
}

#[test]
fn create_atomically_creates_the_file_with_its_bytes_and_leaves_no_temporary_file() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("record.toml");

    create_atomically(&target, b"new", Mode::Umask).unwrap();

    assert_eq!(fs::read(&target).unwrap(), b"new");
    assert_eq!(names(dir.path()), ["record.toml"]);
}

#[test]
fn a_file_at_the_path_fails_with_already_exists_at_the_link_step_and_is_left_unchanged() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("record.toml");
    put(&target, "old");

    let error = create_atomically(&target, b"new", Mode::Umask).unwrap_err();

    assert_eq!(error.step, WriteStep::Link);
    assert_eq!(error.source.kind(), io::ErrorKind::AlreadyExists);
    assert_eq!(error.path, target);
    assert_eq!(fs::read(&target).unwrap(), b"old");
    assert_eq!(names(dir.path()), ["record.toml"]);
}

#[test]
fn a_directory_at_the_path_fails_with_already_exists_and_keeps_what_is_inside() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("record");
    fs::create_dir(&target).unwrap();
    put(&target.join("inside"), "kept");

    let error = create_atomically(&target, b"new", Mode::Umask).unwrap_err();

    assert_eq!(error.step, WriteStep::Link);
    assert_eq!(error.source.kind(), io::ErrorKind::AlreadyExists);
    assert_eq!(fs::read(target.join("inside")).unwrap(), b"kept");
    assert_eq!(names(dir.path()), ["record"]);
}

#[cfg(unix)]
#[test]
fn a_symbolic_link_at_the_path_fails_and_the_missing_file_it_leads_to_is_never_created() {
    let dir = tempfile::tempdir().unwrap();
    let victim = dir.path().join("victim");
    let target = dir.path().join("record.toml");
    std::os::unix::fs::symlink(&victim, &target).unwrap();

    let error = create_atomically(&target, b"new", Mode::Umask).unwrap_err();

    assert_eq!(error.step, WriteStep::Link);
    assert_eq!(error.source.kind(), io::ErrorKind::AlreadyExists);
    assert!(!victim.exists());
    assert_eq!(fs::read_link(&target).unwrap(), victim);
    assert_eq!(names(dir.path()), ["record.toml"]);
}

#[test]
fn when_eight_threads_create_one_file_at_once_one_succeeds_and_the_others_get_already_exists() {
    const THREADS: usize = 8;
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("record.toml");
    let start = Barrier::new(THREADS);

    let results: Vec<_> = thread::scope(|scope| {
        let handles: Vec<_> = (0..THREADS)
            .map(|n| {
                let (target, start) = (&target, &start);
                scope.spawn(move || {
                    start.wait();
                    create_atomically(target, &[u8::try_from(n).unwrap(); 4096], Mode::Umask)
                        .map(|()| n)
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });

    let winners: Vec<usize> = results
        .iter()
        .filter_map(|r| r.as_ref().ok())
        .copied()
        .collect();
    assert_eq!(winners.len(), 1, "exactly one create succeeds");
    for error in results.iter().filter_map(|r| r.as_ref().err()) {
        assert_eq!(error.step, WriteStep::Link);
        assert_eq!(error.source.kind(), io::ErrorKind::AlreadyExists);
    }
    let winner = u8::try_from(winners[0]).unwrap();
    assert_eq!(fs::read(&target).unwrap(), vec![winner; 4096]);
    assert_eq!(names(dir.path()), ["record.toml"]);
}

/// Calls `create` with a populate step that writes part of the bytes and
/// then fails at `step`, and asserts that nothing is left at the path and
/// no temporary file stays.
fn assert_populate_failure_leaves_no_file(step: WriteStep) {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("record.toml");

    let failed = create(&target, Mode::Umask, |file| {
        file.write_all(b"part").unwrap();
        Err::<(), _>(Failed::<Infallible>::Step(
            step,
            io::Error::other("injected"),
        ))
    })
    .unwrap_err();
    let Err(error) = failed.at(&target);

    assert_eq!(error.step, step);
    assert_eq!(error.source.to_string(), "injected");
    assert_eq!(names(dir.path()), Vec::<String>::new());
}

#[test]
fn a_failed_write_leaves_no_file_at_the_path_and_no_temporary_file() {
    assert_populate_failure_leaves_no_file(WriteStep::Write);
}

#[test]
fn a_failed_sync_leaves_no_file_at_the_path_and_no_temporary_file() {
    assert_populate_failure_leaves_no_file(WriteStep::Sync);
}

#[test]
fn a_missing_directory_fails_at_create_and_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("missing").join("record.toml");

    let error = create_atomically(&target, b"new", Mode::Umask).unwrap_err();

    assert_eq!(error.step, WriteStep::Create);
    assert_eq!(error.source.kind(), io::ErrorKind::NotFound);
    assert_eq!(names(dir.path()), Vec::<String>::new());
}

#[test]
fn the_error_for_a_taken_path_says_that_the_path_already_exists() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("record.toml");
    put(&target, "old");

    let error = create_atomically(&target, b"new", Mode::Umask).unwrap_err();

    assert_eq!(
        error.to_string(),
        format!(
            "cannot create {}, because it already exists",
            target.display()
        )
    );
}

#[cfg(unix)]
#[test]
fn the_new_file_gets_the_bits_of_its_mode() {
    use std::os::unix::fs::PermissionsExt as _;

    let dir = tempfile::tempdir().unwrap();
    let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
    // std creates a file with 0666 less the umask, so this file shows what
    // the umask allows without reading the umask.
    let reference = dir.path().join("reference");
    put(&reference, "");
    let private = dir.path().join("private");
    let kept = dir.path().join("kept");

    create_atomically(&private, b"key", Mode::Private).unwrap();
    create_atomically(&kept, b"text", Mode::Keep).unwrap();

    assert_eq!(mode(&private), 0o600);
    assert_eq!(mode(&kept), mode(&reference));
}

#[test]
fn each_write_step_keeps_the_number_it_was_released_with_and_link_comes_last() {
    let steps = [
        WriteStep::Create,
        WriteStep::Write,
        WriteStep::Sync,
        WriteStep::Rename,
        WriteStep::SyncDirectory,
        WriteStep::Link,
    ];
    assert_eq!(steps.map(|step| step as isize), [0, 1, 2, 3, 4, 5]);
}
