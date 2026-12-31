//! The writes of `skills install`, which create a skill's file only where
//! nothing is, and replace it only while it is still the file that install
//! read. crumbkit's `completion install` keeps the same steps in a module of
//! its own, because neither crate offers them to tools.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crumbkit_durable::{Mode, WriteError, WriteStep, create_atomically, write_atomically};

/// The reason of a row whose file appeared after install found none.
const CREATED: &str = "created by something else during install";
/// The reason of a row whose file changed after install read it.
const CHANGED: &str = "changed by something else during install";

/// What a file was when install read it: its length and modification time,
/// and on Unix its device and inode number, so a file that something else
/// wrote or put at the path afterwards no longer matches.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Seen {
    len: u64,
    modified: Option<SystemTime>,
    #[cfg(unix)]
    node: (u64, u64),
}

/// Returns what the file at `path` is now, after any symbolic link, or
/// `None` when nothing that can be read is there.
pub(super) fn seen(path: &Path) -> Option<Seen> {
    let metadata = fs::metadata(path).ok()?;
    Some(Seen {
        len: metadata.len(),
        modified: metadata.modified().ok(),
        #[cfg(unix)]
        node: {
            use std::os::unix::fs::MetadataExt;
            (metadata.dev(), metadata.ino())
        },
    })
}

/// Why install wrote nothing.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Refused {
    /// Something else wrote the path after install read it, so install
    /// leaves the file there, for this reason.
    Raced(&'static str),
    /// The write failed, for this reason.
    Failed(String),
}

/// Creates the file at `path` holding `bytes`, where install found nothing.
/// Anything at `path` by then is left as it is.
pub(super) fn create(path: &Path, bytes: &[u8]) -> Result<(), Refused> {
    before_write(path);
    create_atomically(path, bytes, Mode::Umask).map_err(|error| match error {
        WriteError {
            step: WriteStep::Link,
            ref source,
            ..
        } if source.kind() == io::ErrorKind::AlreadyExists => Refused::Raced(CREATED),
        error => Refused::Failed(error.source.to_string()),
    })
}

/// Replaces the file at `path`, which `before` describes as install read
/// it, with `bytes`, unless the file changed since.
pub(super) fn replace(path: &Path, bytes: &[u8], before: Option<&Seen>) -> Result<(), Refused> {
    before_write(path);
    // RUST-10: this check catches a write that ends before it and changes the
    // file's length, modification time or, on Unix, device or inode number.
    // It misses an in-place write that keeps the length and lands within the
    // file system's timestamp resolution, which is 1 second on HFS+ and 2
    // seconds on FAT and exFAT. It also misses a write between the check and
    // the rename, a window that includes writing and syncing the temporary
    // file. A rename that fails when the target changed would close the
    // window, and std has none.
    if before.is_none() || seen(path).as_ref() != before {
        return Err(Refused::Raced(CHANGED));
    }
    overwrite(path, bytes)
}

/// Replaces whatever is at `path` with `bytes`, as `--force` asks.
pub(super) fn overwrite(path: &Path, bytes: &[u8]) -> Result<(), Refused> {
    write_atomically(path, bytes, Mode::Umask)
        .map_err(|error| Refused::Failed(error.source.to_string()))
}

/// Writes each of the skill's other `files` that differs into the folder
/// of `file`, then `text` to `file`, its `SKILL.md`, unless that already
/// holds it, and returns whether it wrote anything. `old` is the text of
/// `SKILL.md` when install read it, and `before` what the file was then.
///
/// Without `force`, each file is created where install found nothing, in a
/// folder with no `SKILL.md` and beside install's own `SKILL.md` alike, and
/// a `SKILL.md` of install's own is replaced only while it is unchanged. A
/// file beside install's own `SKILL.md` that differs belongs to install, so
/// it is replaced as it is. A write that is refused names its path, and
/// the files after it stay unwritten.
pub(super) fn write_copy(
    files: &[(&str, &str)],
    file: &Path,
    text: &str,
    old: Option<&str>,
    before: Option<&Seen>,
    force: bool,
) -> Result<bool, (PathBuf, Refused)> {
    let claim = !force && old.is_none();
    let folder = file.parent().unwrap_or(file);
    let mut written = false;
    for (name, body) in files {
        let path = folder.join(name);
        let current = fs::read_to_string(&path);
        if current.as_ref().is_ok_and(|current| current == body) {
            continue;
        }
        let absent = current.is_err_and(|error| error.kind() == io::ErrorKind::NotFound);
        let wrote = if claim || (absent && !force) {
            create(&path, body.as_bytes())
        } else {
            before_write(&path);
            overwrite(&path, body.as_bytes())
        };
        wrote.map_err(|refused| (path, refused))?;
        written = true;
    }
    if old != Some(text) {
        let wrote = match old {
            None if claim => create(file, text.as_bytes()),
            Some(_) if !force => replace(file, text.as_bytes(), before),
            _ => overwrite(file, text.as_bytes()),
        };
        wrote.map_err(|refused| (file.to_owned(), refused))?;
        written = true;
    }
    Ok(written)
}

/// What a test runs between install's read of a path and its write.
#[cfg(test)]
type Hook = Box<dyn FnMut(&Path)>;

#[cfg(test)]
thread_local! {
    /// The hook that [`interrupt`] set on this thread, if any.
    static HOOK: std::cell::RefCell<Option<Hook>> = const { std::cell::RefCell::new(None) };
}

/// Makes `hook` run on this thread with the path of each later write, just
/// before install checks the path and writes it.
#[cfg(test)]
pub(super) fn interrupt(hook: impl FnMut(&Path) + 'static) {
    HOOK.with(|slot| *slot.borrow_mut() = Some(Box::new(hook)));
}

/// Runs the hook that a test set with [`interrupt`], and nothing elsewhere.
fn before_write(path: &Path) {
    #[cfg(test)]
    HOOK.with(|slot| {
        if let Some(hook) = slot.borrow_mut().as_mut() {
            hook(path);
        }
    });
    #[cfg(not(test))]
    let _ = path;
}
