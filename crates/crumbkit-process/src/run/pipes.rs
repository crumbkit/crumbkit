//! The threads that read the child's output pipes and write its input, and
//! the time at which they stop waiting on a pipe.

use std::io::{self, Read, Write};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use zeroize::{Zeroize, Zeroizing};

use super::output::{Captured, Keeper, OutputCopy};
use crate::sys::{self, Pipe};

#[cfg(test)]
mod tests;

/// How long a read or a write waits on a pipe before it checks again
/// whether the run's drain has ended.
///
/// A second pipe whose writer the run closes could wake the wait at once,
/// but std on macOS creates a pipe and sets close-on-exec in two steps, so
/// a child that another thread starts in between would hold that writer
/// open.
const CHECK: Duration = Duration::from_millis(100);

/// The size of each read from a pipe.
const CHUNK: usize = 8 * 1024;

/// The most that a reader takes from its pipe, without waiting, once the
/// drain deadline has passed.
///
/// RUST-10: the sweep keeps the end of the output of a child whose last
/// writes sat in the pipe while a copy function blocked the reader past the
/// deadline. A pipe holds 64 KiB by default, so the cap covers every byte
/// of such a pipe. A pipe that a process raised above 1 MiB, with `fcntl`
/// on Linux, is not swept in full and loses the rest; a larger cap fixes
/// that. The cap also bounds what a process outside the group that never
/// stops writing can add to the run.
const SWEEP: usize = 1024 * 1024;

/// The time at which the run's readers and writer stop waiting on their
/// pipes, which the run sets once it has reaped the child.
#[derive(Debug, Default)]
pub(super) struct Ends(OnceLock<Instant>);

impl Ends {
    /// Makes every wait on a pipe end at `at`, unless a time was set
    /// before, which then stands.
    pub(super) fn set(&self, at: Instant) {
        let _ = self.0.set(at);
    }

    /// Returns the time at which waits end, once it is set.
    fn at(&self) -> Option<Instant> {
        self.0.get().copied()
    }

    /// Waits until `pipe` can be read, or written when `write` is true, and
    /// returns true, or returns false once the waits end.
    fn ready(&self, pipe: impl Pipe + Copy, write: bool) -> io::Result<bool> {
        loop {
            let wait = match self.at() {
                None => CHECK,
                Some(at) => {
                    let left = at.saturating_duration_since(Instant::now());
                    if left.is_zero() {
                        return Ok(false);
                    }
                    left.min(CHECK)
                }
            };
            if sys::ready(pipe, write, wait)? {
                return Ok(true);
            }
        }
    }
}

/// What the reader of one output stream kept, and when its first byte
/// arrived.
#[derive(Debug)]
pub(super) struct Kept {
    pub(super) captured: Captured,
    pub(super) first: Option<Instant>,
}

/// Reads `pipe` until it ends or the waits of `ends` end, keeps its bytes
/// with `keeper`, and calls `over` when the keeper asks to stop the child.
/// It keeps reading after that, so the child never waits on a full pipe
/// while it is stopped. When the waits end before the pipe does, the reader
/// on Unix then takes what the pipe already holds, without waiting, up to
/// [`SWEEP`] bytes, and treats those bytes as it treats every other read.
/// On Windows it stops at once, because a read there waits until the pipe
/// holds bytes or closes.
///
/// The chunk buffer that each read fills is cleared after the keeper and
/// the copy function have seen its bytes, and again when the reader ends,
/// returns an error or unwinds from a panic, because the child's output can
/// hold a secret.
pub(super) fn read<P>(
    pipe: P,
    ends: &Ends,
    keeper: Keeper,
    copy: Option<&OutputCopy>,
    over: impl Fn(),
) -> io::Result<Kept>
where
    P: Read + Pipe,
{
    let mut chunk = Zeroizing::new([0; CHUNK]);
    read_through(pipe, ends, keeper, copy, over, &mut chunk)
}

/// Does what [`read`] does, reading each chunk into `chunk` and clearing
/// the bytes of each read once they are kept.
fn read_through<P>(
    mut pipe: P,
    ends: &Ends,
    mut keeper: Keeper,
    copy: Option<&OutputCopy>,
    over: impl Fn(),
    chunk: &mut [u8; CHUNK],
) -> io::Result<Kept>
where
    P: Read + Pipe,
{
    let mut taker = Taker {
        keeper: &mut keeper,
        copy,
        over,
        first: None,
        panicked: false,
    };
    let mut open = true;
    while ends.ready(&pipe, false)? {
        match read_once(&mut pipe, chunk)? {
            Some(0) => {
                open = false;
                break;
            }
            Some(read) => taker.take(&mut chunk[..read]),
            None => {}
        }
    }
    if open && sys::SWEEPS {
        sweep(&mut pipe, chunk, &mut taker)?;
    }
    if taker.panicked {
        return Err(io::Error::other("the copy function panicked"));
    }
    let first = taker.first;
    Ok(Kept {
        captured: keeper.finish(),
        first,
    })
}

/// Takes what `pipe` already holds, without waiting, until it ends, holds
/// nothing, or [`SWEEP`] bytes have been taken.
fn sweep<P>(
    pipe: &mut P,
    chunk: &mut [u8; CHUNK],
    taker: &mut Taker<'_, impl Fn()>,
) -> io::Result<()>
where
    P: Read + Pipe,
{
    let mut left = SWEEP;
    while left > 0 && sys::ready(&*pipe, false, Duration::ZERO)? {
        let want = left.min(CHUNK);
        match read_once(pipe, &mut chunk[..want])? {
            Some(0) => break,
            Some(read) => {
                left -= read;
                taker.take(&mut chunk[..read]);
            }
            None => {}
        }
    }
    Ok(())
}

/// Reads once from `pipe` into `chunk`, and returns the count of bytes
/// read, or `None` when a signal interrupted the read.
fn read_once(pipe: &mut impl Read, chunk: &mut [u8]) -> io::Result<Option<usize>> {
    match pipe.read(chunk) {
        Ok(read) => Ok(Some(read)),
        Err(error) if error.kind() == io::ErrorKind::Interrupted => Ok(None),
        Err(error) => Err(error),
    }
}

/// What a reader does with each chunk that it reads: it notes when the
/// first byte arrived, gives the chunk to the copy function until that
/// panics, keeps it with the keeper, clears it, and calls `over` when the
/// keeper asks to stop the child.
struct Taker<'a, F> {
    keeper: &'a mut Keeper,
    copy: Option<&'a OutputCopy>,
    over: F,
    first: Option<Instant>,
    panicked: bool,
}

impl<F: Fn()> Taker<'_, F> {
    /// Takes `bytes`, which a read has just filled, and clears them.
    fn take(&mut self, bytes: &mut [u8]) {
        self.first.get_or_insert_with(Instant::now);
        if let Some(out) = self.copy
            && catch_unwind(AssertUnwindSafe(|| out.send(bytes))).is_err()
        {
            self.copy = None;
            self.panicked = true;
        }
        let stop = self.keeper.add(bytes);
        bytes.zeroize();
        if stop {
            (self.over)();
        }
    }
}

/// Writes `bytes` to `pipe` and closes it. It stops early, without a
/// failure, when the child closes its end or the waits of `ends` end,
/// because a child that exits without reading its input has answered.
pub(super) fn write<P>(mut pipe: P, bytes: &[u8], ends: &Ends)
where
    P: Write + Pipe,
{
    if sys::unblock(&pipe).is_err() {
        return;
    }
    let mut rest = bytes;
    while !rest.is_empty() {
        match ends.ready(&pipe, true) {
            Ok(true) => {}
            Ok(false) | Err(_) => return,
        }
        match pipe.write(rest) {
            Ok(0) => return,
            Ok(written) => rest = &rest[written..],
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::Interrupted | io::ErrorKind::WouldBlock
                ) => {}
            Err(_) => return,
        }
    }
}
