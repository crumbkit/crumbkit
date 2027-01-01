// The crate docs are the README, so its example runs as a doctest. The README
// links to files in the repository, which work on GitHub. The definitions below
// come first, so rustdoc uses them for the same labels (ADR-0013).
//! [`write_atomically`]: crate::write_atomically
//! [`write_atomically_with`]: crate::write_atomically_with
//! [`create_atomically`]: crate::create_atomically
//! [`link_target`]: crate::link_target
//! [`private_dir`]: crate::private_dir
//! [`read_capped`]: crate::read_capped
//! [`Mode`]: crate::Mode
//! [`WriteError`]: crate::WriteError
//! [`PathLock::acquire`]: crate::PathLock::acquire
//! [`PathLock::still_current`]: crate::PathLock::still_current
//! [`LockError`]: crate::LockError
#![doc = include_str!("../README.md")]
#![cfg_attr(test, allow(clippy::disallowed_methods, reason = "BASE-5: test code"))]

mod create;
mod link;
mod lock;
mod platform;
mod private_dir;
mod read;
mod write;

pub use crate::create::create_atomically;
pub use crate::link::link_target;
pub use crate::lock::{LockError, LockStep, PathLock};
pub use crate::private_dir::private_dir;
pub use crate::read::read_capped;
pub use crate::write::{Mode, WriteError, WriteStep, write_atomically, write_atomically_with};
