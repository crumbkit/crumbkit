//! The calls whose form differs between Unix and Windows: choosing the
//! temporary file's permission bits and creating it with them, syncing the directory after the rename,
//! opening, identifying and checking the owner of a lock file, and the
//! error of too many symbolic links.

#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

#[cfg(unix)]
pub(crate) use unix::{
    Bits, Caller, Identity, bits, check_link_owner, check_owner, file_identity, open_lock,
    open_new, path_identity, set_bits, sync_directory, too_many_links,
};
#[cfg(windows)]
pub(crate) use windows::{
    Bits, Caller, Identity, bits, check_link_owner, check_owner, file_identity, open_lock,
    open_new, path_identity, set_bits, sync_directory, too_many_links,
};
