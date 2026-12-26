use std::fs;
use std::io;
use std::path::Path;

use super::read_capped;

/// Writes `bytes` to `path` in place, as a file that a test sets up.
fn put(path: &Path, bytes: &[u8]) {
    #[expect(
        clippy::disallowed_methods,
        reason = "the tests write the files that read_capped then reads"
    )]
    fs::write(path, bytes).unwrap();
}

#[test]
fn a_file_under_the_limit_comes_back_whole() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("config.toml");
    put(&file, b"theme = \"dark\"\n");

    assert_eq!(read_capped(&file, 1024).unwrap(), b"theme = \"dark\"\n");
}

#[test]
fn a_file_of_exactly_the_limit_comes_back_whole() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("config.toml");
    put(&file, b"0123456789");

    assert_eq!(read_capped(&file, 10).unwrap(), b"0123456789");
}

#[test]
fn a_file_one_byte_over_the_limit_fails_as_too_large() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("config.toml");
    put(&file, b"0123456789!");

    let error = read_capped(&file, 10).unwrap_err();

    assert_eq!(error.kind(), io::ErrorKind::FileTooLarge);
    let message = error.to_string();
    assert!(message.contains(&*file.to_string_lossy()), "{message}");
    assert!(message.contains("10 bytes"), "{message}");
}

#[test]
fn an_empty_file_comes_back_empty_even_with_a_limit_of_zero() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("empty");
    put(&file, b"");

    assert_eq!(read_capped(&file, 0).unwrap(), b"");
}

#[test]
fn a_limit_of_zero_refuses_a_file_of_one_byte() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("one");
    put(&file, b"x");

    assert_eq!(
        read_capped(&file, 0).unwrap_err().kind(),
        io::ErrorKind::FileTooLarge
    );
}

#[test]
fn the_largest_limit_reads_a_small_file() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("config.toml");
    put(&file, b"small");

    assert_eq!(read_capped(&file, u64::MAX).unwrap(), b"small");
}

#[test]
fn a_missing_file_fails_with_not_found() {
    let dir = tempfile::tempdir().unwrap();

    assert_eq!(
        read_capped(&dir.path().join("absent"), 1024)
            .unwrap_err()
            .kind(),
        io::ErrorKind::NotFound
    );
}

#[cfg(unix)]
#[test]
fn a_directory_fails_with_the_read_error() {
    let dir = tempfile::tempdir().unwrap();

    assert_eq!(
        read_capped(dir.path(), 1024).unwrap_err().kind(),
        io::ErrorKind::IsADirectory
    );
}

#[cfg(unix)]
#[test]
fn an_endless_file_stops_one_byte_past_the_limit() {
    let error = read_capped(Path::new("/dev/zero"), 16).unwrap_err();

    assert_eq!(error.kind(), io::ErrorKind::FileTooLarge);
}
