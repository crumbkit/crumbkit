//! Making, or checking, a directory that only its owner can use.

use std::fs;
use std::io;
use std::path::Path;

use crate::platform::{self, Caller};

#[cfg(test)]
mod tests;

/// Makes the directory `path` when nothing is there, then checks that
/// `path` is a directory and, on Unix, that the process's effective user
/// owns it and its group and other users have no access. A tool uses it
/// for the directory that holds a socket or a file with a secret in it.
///
/// It makes only `path` itself, never a parent, with mode 0700 less the
/// umask on Unix. Then, for a directory it made and one that was already
/// there alike, it checks with one `lstat`, which follows no symbolic link
/// at `path`, that `path` is a directory. On Unix it also checks that the
/// process's effective user owns the directory and that its mode gives its
/// group and other users no access. A directory that fails a check is left
/// as it is: its mode is not changed and nothing in it is removed.
///
/// On Windows it checks only that `path` is a directory and not a link or
/// a junction. The owner and the access list are not checked, and a new
/// directory takes its access list from its parent.
///
/// The directories above `path` are not checked, and the check reads
/// `path` once, when the function runs. Another user who can write to a
/// directory above `path` can move the checked directory away or put a
/// link in its place before the tool uses it, so a tool calls this only
/// for a path whose directories above it no other user can write.
///
/// # Errors
///
/// Returns the operating system's error when the directory cannot be made
/// for a reason other than something already at `path`, such as
/// `NotFound` for a missing parent, and when the `lstat` fails. Something
/// at `path` that is not a directory, a symbolic link included, fails with
/// `NotADirectory`. On Unix a directory that another user owns, or whose
/// mode gives its group or other users any access, fails with
/// `PermissionDenied` and a message that names the owner's uid or the
/// mode.
pub fn private_dir(path: &Path) -> io::Result<()> {
    private_dir_as(path, Caller::current())
}

/// Does what [`private_dir`] does, as `caller`.
pub(crate) fn private_dir_as(path: &Path, caller: Caller) -> io::Result<()> {
    match platform::create_private_dir(path) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
        Err(error) => return Err(error),
    }
    let metadata = fs::symlink_metadata(path)?;
    if !metadata.is_dir() {
        let what = if metadata.file_type().is_symlink() {
            "a symbolic link, not a directory"
        } else {
            "not a directory"
        };
        return Err(io::Error::new(
            io::ErrorKind::NotADirectory,
            format!("{} is {what}", path.display()),
        ));
    }
    platform::check_private_dir(&metadata, path, caller)
}
