// The crate docs are the README, so its example runs as a doctest. The
// definition below comes first, so rustdoc uses it for the README's label
// (ADR-0013).
//! [`is_ignored`]: crate::is_ignored
#![doc = include_str!("../README.md")]
#![cfg_attr(test, allow(clippy::disallowed_methods, reason = "BASE-5: test code"))]

#[cfg(unix)]
use std::ffi::c_int;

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
    // SAFETY: on every Unix target where `libc::sigaction` has the
    // `sa_sigaction` field that this function reads, each of its fields is
    // an integer, a set of integers, padding, a raw pointer or an `Option`
    // of a function pointer, alone or in a union, so all zero bytes make a
    // valid value.
    let mut old = unsafe { std::mem::zeroed::<libc::sigaction>() };
    // SAFETY: with a null new action, `sigaction` changes no disposition and
    // only writes the current disposition of `signal` to `old`, which is
    // valid for writes of a whole `sigaction`. A libc may write only some
    // fields, as musl leaves `sa_restorer` and most of `sa_mask` alone, and
    // the bytes it leaves keep their zeros, so `old` stays a valid value.
    // It returns -1 for a number that is not a signal.
    let read = unsafe { libc::sigaction(signal, std::ptr::null(), &raw mut old) };
    // Every libc writes the handler when the call succeeds, so only that
    // field is read.
    read == 0 && old.sa_sigaction == libc::SIG_IGN
}
