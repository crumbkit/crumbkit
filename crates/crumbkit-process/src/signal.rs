//! Unix signal disposition check (folded from `crumbkit-signal`).

#[cfg(unix)]
use std::ffi::c_int;

/// Returns whether the process ignores `signal` now, as a tool started with
/// nohup ignores SIGHUP. Reads the disposition with `sigaction` without
/// modifying any signal handler.
#[cfg(unix)]
#[must_use]
#[expect(
    unsafe_code,
    reason = "no safe API reads a signal's disposition without installing a handler"
)]
pub fn is_signal_ignored(signal: c_int) -> bool {
    // SAFETY: `libc::sigaction` is a plain C struct of integers/pointers/padding,
    // so zero-initialization produces a valid value before `sigaction` writes to it.
    let mut old = unsafe { std::mem::zeroed::<libc::sigaction>() };
    // SAFETY: Passing a null `act` pointer queries the current disposition without
    // modifying it and writes into the valid `old` pointer.
    let read = unsafe { libc::sigaction(signal, std::ptr::null(), &raw mut old) };
    read == 0 && old.sa_sigaction == libc::SIG_IGN
}
