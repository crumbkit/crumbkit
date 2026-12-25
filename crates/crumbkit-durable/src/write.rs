//! Replacing a file through a new temporary file, a sync and a rename.

use std::convert::Infallible;
use std::error::Error;
use std::ffi::{OsStr, OsString};
use std::fmt;
use std::fs::{self, File};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

use crate::platform;

#[cfg(test)]
mod tests;

/// The permission bits that [`write_atomically`] gives the new file on Unix.
///
/// New variants may be added in a minor release, so a `match` on a `Mode`
/// needs a wildcard arm.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Readable and writable by the owner alone, `0600`, for a file such as
    /// a key.
    Private,
    /// `0666` less the process's umask, as a file that `File::create` makes.
    Umask,
    /// The permission bits of the regular file at the path when the write
    /// begins, without the set-user-ID, set-group-ID and sticky bits.
    ///
    /// The bits are set exactly, whatever the umask, only when one `lstat`
    /// of the path reports the process's effective user as the owner and a
    /// link count of 1, so a file that an editor or a person made `0640` or
    /// `0755` stays so. Otherwise the new file gets the old bits less the
    /// umask: for a file that another user owns, and for a file with more
    /// than one link. The cost of the rule is that the writer's own file
    /// with a second hard link also loses any bit the umask removes.
    ///
    /// The new file is owned by the writing process's user, as any new
    /// file is. When nothing is at the path, or a symbolic link or anything
    /// else that is not a regular file is there, the new file gets `0666`
    /// less the umask, as with [`Mode::Umask`], and a link's target never
    /// lends its bits.
    Keep,
    /// `0777` less the process's umask, as a linker gives a program it
    /// builds, for a script or a program that a tool installs. The old
    /// file's bits are never kept.
    Executable,
}

/// The step of [`write_atomically`] or
/// [`create_atomically`](crate::create_atomically) that failed.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WriteStep {
    /// Creating the temporary file, and under [`Mode::Keep`] reading the
    /// target's bits and setting them on the temporary file. The target is
    /// unchanged.
    Create,
    /// Writing the bytes to the temporary file. The target is unchanged.
    Write,
    /// Syncing the temporary file to disk. The target is unchanged.
    Sync,
    /// Renaming the temporary file over the target. The target is
    /// unchanged.
    Rename,
    /// Syncing the target's directory after the rename or the link. The
    /// target already holds the new bytes, and after a power loss it may
    /// hold the old bytes, or no file after a link, never part of either.
    SyncDirectory,
    /// Linking the temporary file to the path that
    /// [`create_atomically`](crate::create_atomically) creates, which fails
    /// with `AlreadyExists` when anything is at the path. Nothing is
    /// created.
    Link,
}

/// Why [`write_atomically`] failed: the step, the file it was asked to
/// replace and the operating system's error.
///
/// Its `Display` names the step and the file in one sentence, and
/// `source` returns the operating system's error.
#[non_exhaustive]
#[derive(Debug)]
pub struct WriteError {
    /// The step that failed.
    pub step: WriteStep,
    /// The file that [`write_atomically`] was asked to replace.
    pub path: PathBuf,
    /// The operating system's error.
    pub source: io::Error,
}

impl fmt::Display for WriteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let path = self.path.display();
        match self.step {
            WriteStep::Create => write!(f, "cannot create a temporary file to replace {path}"),
            WriteStep::Write => write!(f, "cannot write the temporary file that replaces {path}"),
            WriteStep::Sync => write!(
                f,
                "cannot sync the temporary file that replaces {path} to disk"
            ),
            WriteStep::Rename => write!(f, "cannot rename the temporary file over {path}"),
            WriteStep::Link if self.source.kind() == io::ErrorKind::AlreadyExists => {
                write!(f, "cannot create {path}, because it already exists")
            }
            WriteStep::Link => write!(f, "cannot link the new file to {path}"),
            WriteStep::SyncDirectory => write!(
                f,
                "wrote {path}, but cannot sync its directory, so after a power loss it may not hold the new bytes"
            ),
        }
    }
}

impl Error for WriteError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(&self.source)
    }
}

/// An `io::Error` made from a [`WriteError`] has the kind of the operating
/// system's error and carries the `WriteError` as its inner error.
impl From<WriteError> for io::Error {
    fn from(error: WriteError) -> Self {
        Self::new(error.source.kind(), error)
    }
}

/// The number of temporary names that [`write_atomically`] tries before it
/// fails with `AlreadyExists`.
const NAMES: u32 = 16;

/// Replaces the file at `path` with `bytes`, so a reader, and after a
/// crash or a power loss the file itself, holds the old bytes or the new
/// bytes and never part of either.
///
/// It creates the new file `.<name>.<pid>.<n>.tmp` beside `path`, where
/// `<name>` is `path`'s file name, `<pid>` the process's id and `<n>` the
/// first of 0 to 15 at which nothing exists. A name that is taken, such as
/// one that a crash left behind or one that another thread of the process
/// is writing, is skipped, and the file or link there is never opened or
/// removed. It writes `bytes`, syncs the file to disk, renames it over
/// `path`, and on Unix then syncs `path`'s directory, `.` for a bare file
/// name, so the rename survives a power loss.
///
/// A symbolic link at `path` is replaced by a regular file and never
/// followed. The new file has the permission bits of `mode` on Unix, which
/// are the old file's only with [`Mode::Keep`]. On Windows `mode` is
/// ignored, the file inherits
/// its directory's access list, and the directory is not synced, because
/// NTFS journals the rename. The function creates no directory.
///
/// # Errors
///
/// Returns a [`WriteError`] that names the step that failed. A failure
/// before [`WriteStep::SyncDirectory`] leaves `path` unchanged and removes
/// the temporary file. `path` without a file name fails at
/// [`WriteStep::Create`] with `InvalidInput` before any file is opened,
/// and so does a [`Mode::Keep`] write whose `lstat` of `path` fails other
/// than with `NotFound`, such as with `ENOTDIR`,
/// and 16 taken names fail there with `AlreadyExists`. Under
/// [`Mode::Keep`], an `fchmod` of the temporary file that fails fails at
/// [`WriteStep::Create`] too and removes the temporary file. The temporary name
/// is up to 19 bytes longer than `path`'s file name, so on a file system
/// that allows 255 bytes in a name, a file name longer than about 236
/// bytes fails at [`WriteStep::Create`] with `ENAMETOOLONG`. A directory
/// sync that fails with `EINVAL`, `ENOTSUP` or `ENOSYS`, as on some SMB
/// and FUSE mounts that cannot sync a directory, counts as done.
pub fn write_atomically(path: &Path, bytes: &[u8], mode: Mode) -> Result<(), WriteError> {
    replace(path, mode, platform::Caller::current(), |file| {
        write_and_sync(file, bytes)
    })
    .map_err(|failed| failed.step_at(path))
}

/// Replaces the file at `path` with the bytes that `fill` writes into the
/// new file, as [`write_atomically`] replaces it with a slice, for bytes
/// that arrive in parts, such as a copy from a reader, and returns the
/// value that `fill` returns.
///
/// `fill` gets the open temporary file and may write to it in any number
/// of calls. A writer that buffers, such as `BufWriter`, is flushed by
/// `fill` before it returns. Once `fill` returns `Ok`, the file is synced,
/// renamed over `path` and its directory synced, with the same steps,
/// names, permission bits and failures as [`write_atomically`].
///
/// # Errors
///
/// Returns the error of `fill` as it returned it, after the temporary file
/// is removed and with `path` unchanged. A step of the write that fails
/// returns its [`WriteError`] converted with `E::from`, so `fill` can fail
/// with `io::Error`, which has that conversion, or with a caller's own
/// error type. A failure at [`WriteStep::Create`] happens before `fill` is
/// called. A failure at [`WriteStep::SyncDirectory`] drops the value that
/// `fill` returned, and `path` already holds the new bytes. A panic in
/// `fill` leaves the temporary file, as a crash does, and the next write
/// skips its name.
pub fn write_atomically_with<T, E: From<WriteError>>(
    path: &Path,
    mode: Mode,
    fill: impl FnOnce(&mut File) -> Result<T, E>,
) -> Result<T, E> {
    replace(path, mode, platform::Caller::current(), |file| {
        let value = fill(file).map_err(Failed::Fill)?;
        sync(file).map(|()| value)
    })
    .map_err(|failed| failed.at(path).unwrap_or_else(E::from))
}

/// Why the step that fills the temporary file stopped a write.
#[derive(Debug)]
pub(crate) enum Failed<E> {
    /// The caller's fill failed with its own error.
    Fill(E),
    /// A step of the write failed with the operating system's error.
    Step(WriteStep, io::Error),
}

impl Failed<Infallible> {
    /// Returns the [`WriteError`] of a write whose fill cannot fail.
    pub(crate) fn step_at(self, path: &Path) -> WriteError {
        match self.at(path) {
            Ok(never) => match never {},
            Err(error) => error,
        }
    }
}

impl<E> Failed<E> {
    /// Returns the caller's own error as it was, or a [`WriteError`] that
    /// names the step and `path`.
    pub(crate) fn at(self, path: &Path) -> Result<E, WriteError> {
        match self {
            Self::Fill(error) => Ok(error),
            Self::Step(step, source) => Err(WriteError {
                step,
                path: path.to_path_buf(),
                source,
            }),
        }
    }
}

/// Writes `bytes` to the temporary file and syncs it, the fill of a write
/// that takes its bytes as one slice.
pub(crate) fn write_and_sync(file: &mut File, bytes: &[u8]) -> Result<(), Failed<Infallible>> {
    file.write_all(bytes)
        .map_err(|e| Failed::Step(WriteStep::Write, e))?;
    sync(file)
}

/// Syncs the filled temporary file to disk, which is `F_FULLFSYNC` on
/// macOS.
fn sync<E>(file: &File) -> Result<(), Failed<E>> {
    file.sync_all()
        .map_err(|e| Failed::Step(WriteStep::Sync, e))
}

/// Does what [`write_atomically`] does, as `caller`, with `populate` as the
/// step that fills the temporary file and syncs it. It returns the value
/// that `populate` returns, or the step that failed. `caller` decides
/// whether [`Mode::Keep`] counts the old file as the caller's own.
pub(crate) fn replace<T, E>(
    path: &Path,
    mode: Mode,
    caller: platform::Caller,
    populate: impl FnOnce(&mut File) -> Result<T, Failed<E>>,
) -> Result<T, Failed<E>> {
    let (temporary, value) = filled_temporary(path, mode, caller, populate)?;
    #[expect(
        clippy::disallowed_methods,
        reason = "crumbkit-durable owns the rename of its temporary file over the target"
    )]
    if let Err(error) = fs::rename(&temporary, path) {
        remove_temporary(&temporary);
        return Err(Failed::Step(WriteStep::Rename, error));
    }
    sync_directory_of(path).map(|()| value)
}

/// Creates the temporary file for `path` with the bits of `mode` and fills
/// it with `populate`, and returns its path and the value that `populate`
/// returns. A failed step removes the temporary file.
pub(crate) fn filled_temporary<T, E>(
    path: &Path,
    mode: Mode,
    caller: platform::Caller,
    populate: impl FnOnce(&mut File) -> Result<T, Failed<E>>,
) -> Result<(PathBuf, T), Failed<E>> {
    let Some(name) = path.file_name() else {
        return Err(Failed::Step(
            WriteStep::Create,
            io::Error::new(io::ErrorKind::InvalidInput, "the path names no file"),
        ));
    };
    let at_create = |e| Failed::Step(WriteStep::Create, e);
    let bits = platform::bits(path, mode, caller).map_err(at_create)?;
    let (temporary, mut file) = create(path, name, bits).map_err(at_create)?;
    let written = platform::set_bits(&file, bits)
        .map_err(at_create)
        .and_then(|()| populate(&mut file));
    drop(file);
    match written {
        Ok(value) => Ok((temporary, value)),
        Err(failed) => {
            remove_temporary(&temporary);
            Err(failed)
        }
    }
}

/// Removes the temporary file after a failed step, or after the link that
/// gave its bytes a second name. A removal that fails leaves the file,
/// whose name the next write skips.
pub(crate) fn remove_temporary(temporary: &Path) {
    #[expect(
        clippy::disallowed_methods,
        reason = "crumbkit-durable removes its own temporary file"
    )]
    let _ = fs::remove_file(temporary);
}

/// Syncs the directory that holds `path`, so a rename or a link in it
/// survives a power loss.
pub(crate) fn sync_directory_of<E>(path: &Path) -> Result<(), Failed<E>> {
    directory_sync_settles(platform::sync_directory(directory(path)))
        .map_err(|e| Failed::Step(WriteStep::SyncDirectory, e))
}

/// Creates the first temporary file for `path` whose name is free, and
/// returns its path and the open file.
fn create(path: &Path, name: &OsStr, bits: platform::Bits) -> io::Result<(PathBuf, File)> {
    let mut n = 0;
    loop {
        let temporary = path.with_file_name(temporary_name(name, n));
        match platform::open_new(&temporary, bits) {
            Ok(file) => return Ok((temporary, file)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists && n + 1 < NAMES => n += 1,
            Err(error) => return Err(error),
        }
    }
}

/// Returns the name of temporary file `n` for a target named `name`:
/// `.<name>.<pid>.<n>.tmp`.
pub(crate) fn temporary_name(name: &OsStr, n: u32) -> OsString {
    let mut temporary = OsString::from(".");
    temporary.push(name);
    temporary.push(format!(".{}.{n}.tmp", std::process::id()));
    temporary
}

/// Returns the directory that holds `path`, which is `.` for a bare file
/// name such as `commands.md`.
pub(crate) fn directory(path: &Path) -> &Path {
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    }
}

/// `ENOTSUP` on Apple systems, where it differs from `EOPNOTSUPP` and std
/// gives it no error kind of its own.
const APPLE_ENOTSUP: i32 = 45;

/// Returns the result of a directory sync with `EINVAL`, `ENOTSUP` and
/// `ENOSYS` counted as done, as SQLite counts the first two, because a
/// file system that cannot sync a directory returns them.
///
/// std gives `EINVAL` the kind `InvalidInput`, and `EOPNOTSUPP` and `ENOSYS`
/// the kind `Unsupported`, so `ENOSYS` counts as done with `ENOTSUP`.
/// `ENOTSUP` is `EOPNOTSUPP` on Linux and the BSDs, and a value of its own
/// on Apple systems, which this checks by number.
pub(crate) fn directory_sync_settles(result: io::Result<()>) -> io::Result<()> {
    match result {
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::InvalidInput | io::ErrorKind::Unsupported
            ) || (cfg!(target_vendor = "apple")
                && error.raw_os_error() == Some(APPLE_ENOTSUP)) =>
        {
            Ok(())
        }
        result => result,
    }
}
