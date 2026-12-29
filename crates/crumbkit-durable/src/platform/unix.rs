//! Choosing a file's permission bits, creating a file with them, syncing a directory, opening and
//! identifying a lock file, and making and checking a private directory, on Unix.

use std::fs::{self, File, Metadata, OpenOptions};
use std::io;
use std::os::unix::fs::{
    DirBuilderExt as _, MetadataExt as _, OpenOptionsExt as _, PermissionsExt as _,
};
use std::path::Path;

use crate::Mode;

/// The permission bits that a temporary file gets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Bits {
    /// These bits less the process's umask, as the open applies it.
    Masked(u32),
    /// These bits exactly, which [`set_bits`] sets after the open.
    Exact(u32),
}

/// The bits that a file created with `0666` gets under the umask, as
/// `File::create` makes it.
const UMASK_FILE: Bits = Bits::Masked(0o666);

/// Returns the bits that the file replacing `target` gets under `mode`.
///
/// For [`Mode::Keep`] it reads `target` with one `lstat`, which never
/// follows a symbolic link, and takes the permission bits of a regular file
/// without its set-user-ID, set-group-ID and sticky bits. The bits are
/// exact when that `lstat` reports `caller` as the owner and a link count
/// of 1, and less the umask otherwise. The owner, the link count and the
/// bits come from the same `lstat`, so they describe one file. Nothing at
/// `target`, or anything there that is not a regular file, gives the
/// umask's bits.
///
/// # Errors
///
/// Returns the error of an `lstat` that fails other than with `NotFound`.
pub(crate) fn bits(target: &Path, mode: Mode, caller: Caller) -> io::Result<Bits> {
    Ok(match mode {
        Mode::Private => Bits::Masked(0o600),
        Mode::Umask => UMASK_FILE,
        Mode::Executable => Bits::Masked(0o777),
        Mode::Keep => match fs::symlink_metadata(target) {
            Ok(metadata) if metadata.file_type().is_file() => {
                let kept = metadata.mode() & 0o777;
                if metadata.uid() == caller.0 && metadata.nlink() == 1 {
                    Bits::Exact(kept)
                } else {
                    Bits::Masked(kept)
                }
            }
            Ok(_) => UMASK_FILE,
            Err(error) if error.kind() == io::ErrorKind::NotFound => UMASK_FILE,
            Err(error) => return Err(error),
        },
    })
}

/// Creates the new file `path` for writing with `bits`, and fails with
/// `AlreadyExists` when anything, including a symbolic link, is at `path`.
/// A file that takes [`Bits::Exact`] is created with those bits' owner
/// read and write bits alone, so it never holds wider bits than
/// [`set_bits`] then sets.
///
/// `create_new` is `O_CREAT | O_EXCL`, which never follows a symbolic link,
/// so the open needs no `O_NOFOLLOW`. std opens with `O_CLOEXEC` and retries
/// on `EINTR`.
pub(crate) fn open_new(path: &Path, bits: Bits) -> io::Result<File> {
    let open_bits = match bits {
        Bits::Masked(bits) => bits,
        Bits::Exact(bits) => bits & 0o600,
    };
    #[expect(
        clippy::disallowed_methods,
        reason = "crumbkit-durable owns the creation of its temporary file"
    )]
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(open_bits)
        .open(path)
}

/// Sets the bits of the open temporary `file` with `fchmod` when they are
/// [`Bits::Exact`], which the umask does not reduce, and does nothing for
/// [`Bits::Masked`], which the open already gave it.
pub(crate) fn set_bits(file: &File, bits: Bits) -> io::Result<()> {
    match bits {
        Bits::Masked(_) => Ok(()),
        Bits::Exact(bits) => file.set_permissions(fs::Permissions::from_mode(bits)),
    }
}

/// Syncs the entries of `directory`, so a rename in it survives a power
/// loss. `sync_all` is `fsync`, and `F_FULLFSYNC` on macOS.
pub(crate) fn sync_directory(directory: &Path) -> io::Result<()> {
    File::open(directory)?.sync_all()
}

/// Opens the lock file `path` for writing, creating it with `0600` when it
/// is absent. It fails when `path` is a symbolic link, with `ELOOP` on
/// Linux and macOS and `EMLINK` on FreeBSD, and with `ENXIO` when `path` is
/// a FIFO that no program reads.
///
/// The open never truncates the file. `O_NOFOLLOW` refuses the link, and
/// `O_NONBLOCK` keeps the open of a FIFO from waiting for a reader past the
/// deadline; it changes nothing for a regular file. Both flags come from
/// rustix, because std names no open flag. std opens with `O_CLOEXEC` and
/// retries on `EINTR`.
pub(crate) fn open_lock(path: &Path) -> io::Result<File> {
    let flags = rustix::fs::OFlags::NOFOLLOW | rustix::fs::OFlags::NONBLOCK;
    #[expect(
        clippy::disallowed_methods,
        reason = "crumbkit-durable owns the creation of a lock file"
    )]
    OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(flags.bits().cast_signed())
        .open(path)
}

/// The user that crumbkit-durable compares these owners with: a lock
/// file's owner, the owner of a file that `Mode::Keep` replaces, a private
/// directory's owner, and the owner of a symbolic link that `link_target`
/// reads, where a link that root owns is also accepted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Caller(u32);

impl Caller {
    /// The calling process's effective user.
    pub(crate) fn current() -> Self {
        Self(rustix::process::geteuid().as_raw())
    }

    /// A caller that acts as user `uid`, which lets a test stand in for
    /// another user without root.
    #[cfg(test)]
    pub(crate) fn uid(uid: u32) -> Self {
        Self(uid)
    }
}

/// Fails with `PermissionDenied` when the symbolic link `link`, whose
/// `lstat` gave `metadata`, belongs to a user other than `caller` and
/// root, naming `link` and the owner's uid.
pub(crate) fn check_link_owner(metadata: &Metadata, link: &Path, caller: Caller) -> io::Result<()> {
    let owner = metadata.uid();
    if owner == caller.0 || owner == 0 {
        return Ok(());
    }
    Err(io::Error::new(
        io::ErrorKind::PermissionDenied,
        format!(
            "{} is a symbolic link owned by user {owner}, not user {} or root",
            link.display(),
            caller.0
        ),
    ))
}

/// Fails with `PermissionDenied` when the open lock file belongs to a user
/// other than `caller`, naming `path` and the owner's uid.
pub(crate) fn check_owner(file: &File, path: &Path, caller: Caller) -> io::Result<()> {
    let owner = file.metadata()?.uid();
    if owner == caller.0 {
        return Ok(());
    }
    Err(io::Error::new(
        io::ErrorKind::PermissionDenied,
        format!(
            "{} is owned by user {owner}, not user {}",
            path.display(),
            caller.0
        ),
    ))
}

/// The device and inode of a file, which name it whatever path reaches it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Identity {
    device: u64,
    inode: u64,
}

impl Identity {
    fn of(metadata: &Metadata) -> Self {
        Self {
            device: metadata.dev(),
            inode: metadata.ino(),
        }
    }
}

/// Returns the identity of the open `file`, from `fstat`.
pub(crate) fn file_identity(file: &File) -> io::Result<Identity> {
    Ok(Identity::of(&file.metadata()?))
}

/// Returns the identity of the file at `path`, from `lstat`, which never
/// follows a symbolic link, or `None` when nothing is at `path`.
pub(crate) fn path_identity(path: &Path) -> io::Result<Option<Identity>> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => Ok(Some(Identity::of(&metadata))),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// Returns the error that the kernel gives a lookup through too many
/// symbolic links, `ELOOP`.
pub(crate) fn too_many_links() -> io::Error {
    io::Error::from_raw_os_error(rustix::io::Errno::LOOP.raw_os_error())
}

/// Makes the directory `path`, and no parent, with mode 0700 less the
/// umask.
pub(crate) fn create_private_dir(path: &Path) -> io::Result<()> {
    fs::DirBuilder::new().mode(0o700).create(path)
}

/// Fails with `PermissionDenied` when the directory `path`, whose `lstat`
/// gave `metadata`, belongs to a user other than `caller`, or when its mode
/// gives its group or other users any access, naming the owner or the mode.
pub(crate) fn check_private_dir(
    metadata: &Metadata,
    path: &Path,
    caller: Caller,
) -> io::Result<()> {
    let owner = metadata.uid();
    let mode = metadata.mode() & 0o7777;
    let fault = if owner != caller.0 {
        format!("is owned by user {owner}, not user {}", caller.0)
    } else if mode & 0o077 != 0 {
        format!("has mode {mode:04o}, which lets other users use it")
    } else {
        return Ok(());
    };
    Err(io::Error::new(
        io::ErrorKind::PermissionDenied,
        format!("{} {fault}", path.display()),
    ))
}
