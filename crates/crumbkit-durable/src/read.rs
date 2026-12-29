//! Reading a whole file that may be no larger than a limit.

use std::fs::File;
use std::io::{self, Read as _};
use std::path::Path;

#[cfg(test)]
mod tests;

/// Returns the bytes of the file at `path` when it holds at most `most`
/// bytes.
///
/// It opens `path`, following a symbolic link as `File::open` does, and
/// reads at most one byte more than `most`, whatever the file's size. A
/// file that holds more than `most` bytes fails. A file that grows while
/// it is read is judged by the bytes the read reaches.
///
/// # Errors
///
/// Returns the operating system's error when the open or a read fails,
/// such as `NotFound` for a missing file and `IsADirectory` for a
/// directory on Unix. A file that holds more than `most` bytes fails with
/// `FileTooLarge` and a message that names the path and the limit.
pub fn read_capped(path: &Path, most: u64) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    File::open(path)?
        .take(most.saturating_add(1))
        .read_to_end(&mut bytes)?;
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > most {
        return Err(io::Error::new(
            io::ErrorKind::FileTooLarge,
            format!("{} is larger than {most} bytes", path.display()),
        ));
    }
    Ok(bytes)
}
