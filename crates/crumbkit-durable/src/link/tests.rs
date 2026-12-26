use std::fs;
#[cfg(unix)]
use std::io;
#[cfg(unix)]
use std::os::unix::fs::{MetadataExt as _, symlink};
use std::path::Path;

use super::link_target;
#[cfg(unix)]
use super::{LINKS, link_target_as};
#[cfg(unix)]
use crate::platform::Caller;
#[cfg(unix)]
use crate::{Mode, write_atomically};

/// Writes `text` to `path` in place, as a file that a test sets up.
fn put(path: &Path, text: &str) {
    #[expect(
        clippy::disallowed_methods,
        reason = "the tests write the files that link_target then finds"
    )]
    fs::write(path, text).unwrap();
}

#[test]
fn a_regular_file_is_its_own_target() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("config.toml");
    put(&file, "old");

    assert_eq!(link_target(&file).unwrap(), file);
}

#[test]
fn a_path_where_nothing_exists_is_its_own_target() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("config.toml");

    assert_eq!(link_target(&file).unwrap(), file);
}

#[test]
fn a_bare_file_name_that_is_no_link_stays_bare() {
    assert_eq!(
        link_target(Path::new("crumbkit-durable-link-target-absent.toml")).unwrap(),
        Path::new("crumbkit-durable-link-target-absent.toml")
    );
}

#[cfg(unix)]
#[test]
fn a_relative_link_leads_to_the_file_beside_the_link() {
    let dir = tempfile::tempdir().unwrap();
    put(&dir.path().join("real.toml"), "old");
    let link = dir.path().join("config.toml");
    symlink("real.toml", &link).unwrap();

    assert_eq!(link_target(&link).unwrap(), dir.path().join("real.toml"));
}

#[cfg(unix)]
#[test]
fn a_relative_link_in_a_subdirectory_resolves_from_that_directory() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join("sub")).unwrap();
    put(&dir.path().join("real.toml"), "old");
    let link = dir.path().join("sub").join("config.toml");
    symlink("../real.toml", &link).unwrap();

    let target = link_target(&link).unwrap();

    assert_eq!(target, dir.path().join("sub").join("../real.toml"));
    assert_eq!(fs::read(&target).unwrap(), b"old");
}

#[cfg(unix)]
#[test]
fn an_absolute_link_leads_to_the_path_it_names() {
    let dir = tempfile::tempdir().unwrap();
    let real = dir.path().join("elsewhere.toml");
    let link = dir.path().join("config.toml");
    symlink(&real, &link).unwrap();

    assert_eq!(link_target(&link).unwrap(), real);
}

#[cfg(unix)]
#[test]
fn a_chain_of_links_leads_to_the_file_at_its_end() {
    let dir = tempfile::tempdir().unwrap();
    put(&dir.path().join("real.toml"), "old");
    symlink("real.toml", dir.path().join("second")).unwrap();
    symlink("second", dir.path().join("first")).unwrap();

    assert_eq!(
        link_target(&dir.path().join("first")).unwrap(),
        dir.path().join("real.toml")
    );
}

#[cfg(unix)]
#[test]
fn a_link_to_nothing_leads_to_the_missing_file_so_a_write_creates_it() {
    let dir = tempfile::tempdir().unwrap();
    let link = dir.path().join("config.toml");
    symlink("missing.toml", &link).unwrap();

    let target = link_target(&link).unwrap();
    write_atomically(&target, b"new", Mode::Umask).unwrap();

    assert_eq!(target, dir.path().join("missing.toml"));
    assert_eq!(fs::read(&link).unwrap(), b"new");
    assert!(
        fs::symlink_metadata(&link)
            .unwrap()
            .file_type()
            .is_symlink()
    );
}

#[cfg(unix)]
#[test]
fn a_write_to_the_target_keeps_the_link_and_changes_the_file_it_leads_to() {
    let dir = tempfile::tempdir().unwrap();
    let real = dir.path().join("real.toml");
    put(&real, "old");
    let link = dir.path().join("config.toml");
    symlink("real.toml", &link).unwrap();

    write_atomically(&link_target(&link).unwrap(), b"new", Mode::Keep).unwrap();

    assert_eq!(fs::read_link(&link).unwrap(), Path::new("real.toml"));
    assert_eq!(fs::read(&real).unwrap(), b"new");
}

#[cfg(unix)]
#[test]
fn a_link_to_a_directory_leads_to_the_directory() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join("folder")).unwrap();
    let link = dir.path().join("config.toml");
    symlink("folder", &link).unwrap();

    assert_eq!(link_target(&link).unwrap(), dir.path().join("folder"));
}

/// Makes a chain of `links` links in `dir`, `link0` leading to `link1` and
/// so on, the last leading to `real.toml`, and returns the first.
#[cfg(unix)]
fn chain(dir: &Path, links: u32) -> std::path::PathBuf {
    put(&dir.join("real.toml"), "old");
    for n in 0..links {
        let next = if n + 1 == links {
            "real.toml".to_owned()
        } else {
            format!("link{}", n + 1)
        };
        symlink(next, dir.join(format!("link{n}"))).unwrap();
    }
    dir.join("link0")
}

#[cfg(unix)]
#[test]
fn a_chain_of_forty_links_is_followed_to_its_file() {
    let dir = tempfile::tempdir().unwrap();
    let first = chain(dir.path(), LINKS);

    assert_eq!(link_target(&first).unwrap(), dir.path().join("real.toml"));
}

#[cfg(unix)]
#[test]
fn a_chain_of_forty_one_links_fails_as_the_kernel_fails_too_many_links() {
    let dir = tempfile::tempdir().unwrap();
    let first = chain(dir.path(), LINKS + 1);

    let error = link_target(&first).unwrap_err();

    assert_eq!(
        error.raw_os_error(),
        Some(rustix::io::Errno::LOOP.raw_os_error())
    );
}

#[cfg(unix)]
#[test]
fn a_loop_of_links_fails_as_the_kernel_fails_too_many_links() {
    let dir = tempfile::tempdir().unwrap();
    symlink("b", dir.path().join("a")).unwrap();
    symlink("a", dir.path().join("b")).unwrap();

    let error = link_target(&dir.path().join("a")).unwrap_err();

    assert_eq!(
        error.raw_os_error(),
        Some(rustix::io::Errno::LOOP.raw_os_error())
    );
}

#[cfg(unix)]
#[test]
fn a_path_below_a_regular_file_returns_the_lstat_error() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("plain");
    put(&file, "old");

    let error = link_target(&file.join("config.toml")).unwrap_err();

    assert_eq!(error.kind(), io::ErrorKind::NotADirectory);
}

#[cfg(unix)]
#[test]
fn a_link_into_a_path_below_a_regular_file_returns_the_lstat_error() {
    let dir = tempfile::tempdir().unwrap();
    put(&dir.path().join("plain"), "old");
    let link = dir.path().join("config.toml");
    symlink("plain/config.toml", &link).unwrap();

    let error = link_target(&link).unwrap_err();

    assert_eq!(error.kind(), io::ErrorKind::NotADirectory);
}

/// A caller that acts as a user other than this process's user and root,
/// so every link a test makes belongs to another user.
#[cfg(unix)]
fn another_user() -> Caller {
    let me = rustix::process::geteuid().as_raw();
    Caller::uid(if me == 4242 { 4243 } else { 4242 })
}

#[cfg(unix)]
#[test]
fn a_link_that_another_user_owns_is_refused_with_permission_denied() {
    let dir = tempfile::tempdir().unwrap();
    put(&dir.path().join("real.toml"), "old");
    let link = dir.path().join("config.toml");
    symlink("real.toml", &link).unwrap();

    let error = link_target_as(&link, another_user()).unwrap_err();

    assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
    assert!(
        error.to_string().contains(&*link.to_string_lossy()),
        "{error}"
    );
}

#[cfg(unix)]
#[test]
fn a_regular_file_that_another_user_owns_is_its_own_target() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("config.toml");
    put(&file, "old");

    assert_eq!(link_target_as(&file, another_user()).unwrap(), file);
}

#[cfg(unix)]
#[test]
fn a_link_that_root_owns_is_followed_for_any_user() {
    // /var on macOS, and /bin on Linux distributions that merge /usr, are
    // links that root owns.
    let link = Path::new(if cfg!(target_os = "macos") {
        "/var"
    } else {
        "/bin"
    });
    let metadata = fs::symlink_metadata(link).unwrap();
    assert!(metadata.file_type().is_symlink() && metadata.uid() == 0);

    let target = link_target_as(link, another_user()).unwrap();

    assert_ne!(target, link);
}
