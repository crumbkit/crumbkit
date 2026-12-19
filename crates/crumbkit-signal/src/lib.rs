// The crate docs are the README, so its example runs as a doctest. The
// definition below comes first, so rustdoc uses it for the README's label
// (ADR-0013).
//! [`is_ignored`]: crate::is_ignored
#![doc = include_str!("../README.md")]

#[cfg(unix)]
use std::ffi::c_int;
#[cfg(unix)]
use std::mem::MaybeUninit;

#[cfg(test)]
#[cfg(unix)]
mod tests;

/// Returns whether the process ignores `signal` now, as a tool started with
/// nohup ignores SIGHUP. It reads the disposition with `sigaction` and
/// changes nothing. A failed read, such as for a number that is not a
/// signal, counts as not ignored.
///
/// Ask before installing a handler for `signal`: the handler replaces the
/// ignore, and the answer is false from then on.
#[cfg(unix)]
#[must_use]
#[expect(
    unsafe_code,
    reason = "no safe API reads a signal's disposition without installing a handler (ADR-0273)"
)]
pub fn is_ignored(signal: c_int) -> bool {
    let mut old = MaybeUninit::<libc::sigaction>::uninit();
    // SAFETY: with a null new action, `sigaction` only writes the current
    // disposition of `signal` to `old`, which is valid for one write of a
    // `sigaction`. It returns -1 and writes nothing for a number that is not
    // a signal.
    let read = unsafe { libc::sigaction(signal, std::ptr::null(), old.as_mut_ptr()) };
    if read != 0 {
        return false;
    }
    // SAFETY: `sigaction` returned 0, so it wrote the whole of `old`.
    let old = unsafe { old.assume_init() };
    old.sa_sigaction == libc::SIG_IGN
}
