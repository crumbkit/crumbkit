//! Following the symbolic links at a path to the file that a write through
//! them should replace.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::platform;

#[cfg(test)]
mod tests;

/// The most links that [`link_target`] follows, the number Linux follows
/// in one lookup.
pub(crate) const LINKS: u32 = 40;

/// Returns the path that a write through the symbolic links at `path`
/// should replace, so that [`write_atomically`](crate::write_atomically)
/// to the result changes the file a link leads to and keeps the link.
///
/// When `path` is a symbolic link, it reads the link and goes on with the
/// path it names, which is relative to the link's directory unless it is
/// absolute, until a path is not a link, at most 40 links. It returns the
/// first path that is not a link: a regular file, a directory, anything
/// else, or nothing, so a link that leads nowhere gives the missing path,
/// which a write then creates. A path that is not a link comes back
/// unchanged.
///
/// On Unix it follows only a link that the process's effective user or
/// root owns, so a link that another user planted anywhere in the chain,
/// such as in a shared directory that a person's link leads into, never
/// chooses the file. On Windows the owner is not checked, and a directory
/// junction counts as a link.
///
/// Only the last component of each path is checked. Links in the
/// directories above it stay in the result, and the result is not made
/// absolute or canonical.
///
/// The links are read once, when the function runs. A program that
/// replaces a link between this call and the write that follows changes
/// which file the write reaches, so a tool should call this only for a
/// path whose chain of links passes through no directory that other users
/// can write.
///
/// # Errors
///
/// Returns the operating system's error of an `lstat` that fails other
/// than with `NotFound`, such as `NotADirectory` for a path below a
/// regular file, and of a `readlink` that fails. A link that another user
/// owns fails on Unix with `PermissionDenied` and a message that names the
/// link and its owner's uid. A 41st link fails with
/// the operating system's error for too many links: `ELOOP` on Unix, and
/// `ERROR_CANT_RESOLVE_FILENAME` on Windows.
pub fn link_target(path: &Path) -> io::Result<PathBuf> {
    link_target_as(path, platform::Caller::current())
}

/// Does what [`link_target`] does, as `caller`.
pub(crate) fn link_target_as(path: &Path, caller: platform::Caller) -> io::Result<PathBuf> {
    let mut target = path.to_path_buf();
    let mut followed = 0;
    loop {
        match fs::symlink_metadata(&target) {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                platform::check_link_owner(&metadata, &target, caller)?;
            }
            Ok(_) => return Ok(target),
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(target),
            Err(error) => return Err(error),
        }
        if followed == LINKS {
            return Err(platform::too_many_links());
        }
        let named = fs::read_link(&target)?;
        target = match target.parent() {
            Some(directory) => directory.join(named),
            None => named,
        };
        followed += 1;
    }
}
