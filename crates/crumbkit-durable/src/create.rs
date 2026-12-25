//! Creating a new file whole, through a synced temporary file that a hard
//! link gives the target's name.

use std::fs::{self, File};
use std::path::Path;

use crate::platform;
use crate::write::{Failed, filled_temporary, remove_temporary, sync_directory_of, write_and_sync};
use crate::{Mode, WriteError, WriteStep};

#[cfg(test)]
mod tests;

/// Creates the file at `path` holding `bytes`, and fails with
/// `AlreadyExists` when anything is at `path`, so a reader, and after a
/// crash or a power loss the directory itself, finds either no file or the
/// whole file.
///
/// It writes and syncs a temporary file with the names, permission bits
/// and steps of [`write_atomically`](crate::write_atomically), then gives
/// it the name `path` with a hard link in place of a rename, removes the
/// temporary name, and on Unix syncs `path`'s directory. A hard link never
/// replaces anything, so of two writers that create one path at once, one
/// creates it and the other gets `AlreadyExists`, and a file, directory or
/// symbolic link at `path` is left unchanged and never followed.
///
/// The temporary name is removed after the link, and a removal that fails
/// is not reported, because the file is already created whole. The file
/// then keeps a second link under the temporary name until someone removes
/// it, so a later [`Mode::Keep`] write to `path` gives the old bits less
/// the umask, as for any file with more than one link.
///
/// Under [`Mode::Keep`] the new file gets `0666` less the umask, because
/// any file already at `path` makes the create fail. On Windows `mode` is
/// ignored, as for `write_atomically`, and the file system must support
/// hard links, as NTFS does.
///
/// # Errors
///
/// Returns a [`WriteError`] that names the step that failed. Anything at
/// `path` fails at [`WriteStep::Link`] with `AlreadyExists`. A failure
/// before [`WriteStep::SyncDirectory`] leaves nothing at `path` that was
/// not there before and removes the temporary file. The other failures are
/// those of `write_atomically`, with [`WriteStep::Link`] in place of
/// [`WriteStep::Rename`]. A failure at [`WriteStep::SyncDirectory`] means
/// `path` holds `bytes`, and after a power loss it may hold no file.
pub fn create_atomically(path: &Path, bytes: &[u8], mode: Mode) -> Result<(), WriteError> {
    create(path, mode, |file| write_and_sync(file, bytes)).map_err(|failed| failed.step_at(path))
}

/// Does what [`create_atomically`] does, with `populate` as the step that
/// fills the temporary file and syncs it.
pub(crate) fn create<E>(
    path: &Path,
    mode: Mode,
    populate: impl FnOnce(&mut File) -> Result<(), Failed<E>>,
) -> Result<(), Failed<E>> {
    let (temporary, ()) = filled_temporary(path, mode, platform::Caller::current(), populate)?;
    #[expect(
        clippy::disallowed_methods,
        reason = "crumbkit-durable creates a file whole by linking its synced temporary file to the target, which fails when anything is there"
    )]
    let linked = fs::hard_link(&temporary, path);
    remove_temporary(&temporary);
    linked.map_err(|e| Failed::Step(WriteStep::Link, e))?;
    sync_directory_of(path)
}
