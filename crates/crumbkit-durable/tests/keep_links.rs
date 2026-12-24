//! `Mode::Keep` and a file with more than one link, under umask `077`.
//!
//! Each test sets the umask to `077`, which is process-wide. This file is a
//! test binary of its own, so no test outside it shares that umask, and
//! every test in it sets the same value.
#![cfg(unix)]

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt as _;
    use std::path::Path;

    use crumbkit_durable::{Mode, write_atomically};

    /// Sets the process's umask to `077`.
    fn umask_077() {
        rustix::process::umask(rustix::fs::Mode::from_raw_mode(0o077));
    }

    /// Writes `text` to `path` in place and gives it exactly `bits`.
    fn put(path: &Path, text: &str, bits: u32) {
        #[expect(
            clippy::disallowed_methods,
            reason = "the tests write the files that write_atomically then finds"
        )]
        fs::write(path, text).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(bits)).unwrap();
    }

    /// Makes `link` a second name of the file at `original`.
    fn hard_link(original: &Path, link: &Path) {
        #[expect(
            clippy::disallowed_methods,
            reason = "the tests give a file a second name to plant a hard link"
        )]
        fs::hard_link(original, link).unwrap();
    }

    /// Returns the permission bits of the file at `path`, without following a
    /// link.
    fn mode_bits(path: &Path) -> u32 {
        fs::symlink_metadata(path).unwrap().permissions().mode() & 0o7777
    }

    #[test]
    fn keep_gives_a_hard_link_to_a_wider_file_its_bits_less_the_umask() {
        umask_077();
        let dir = tempfile::tempdir().unwrap();
        let linked = dir.path().join("linked");
        put(&linked, "linked", 0o644);
        let target = dir.path().join("notes.txt");
        hard_link(&linked, &target);

        write_atomically(&target, b"new", Mode::Keep).unwrap();

        assert_eq!(fs::read(&target).unwrap(), b"new");
        assert_eq!(mode_bits(&target), 0o600);
        assert_eq!(fs::read(&linked).unwrap(), b"linked");
        assert_eq!(mode_bits(&linked), 0o644);
    }

    #[test]
    fn keep_gives_the_writers_own_file_with_one_link_its_exact_bits() {
        umask_077();
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("notes.txt");
        put(&target, "old", 0o644);

        write_atomically(&target, b"new", Mode::Keep).unwrap();

        assert_eq!(fs::read(&target).unwrap(), b"new");
        assert_eq!(mode_bits(&target), 0o644);
    }

    #[test]
    fn keep_gives_the_writers_own_file_with_two_links_its_bits_less_the_umask() {
        umask_077();
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("notes.txt");
        put(&target, "old", 0o644);
        hard_link(&target, &dir.path().join("second-name"));

        write_atomically(&target, b"new", Mode::Keep).unwrap();

        assert_eq!(fs::read(&target).unwrap(), b"new");
        assert_eq!(mode_bits(&target), 0o600);
    }
}
