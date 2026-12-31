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
//! [ADR-0221]: https://github.com/crumbkit/crumbkit/blob/main/docs/decisions/api/effects/durable/0221-the-durable-crate.md
//! [ADR-0222]: https://github.com/crumbkit/crumbkit/blob/main/docs/decisions/api/effects/durable/0222-a-path-lock-checks-its-file-is-still-at-the-path.md
//! [ADR-0285]: https://github.com/crumbkit/crumbkit/blob/main/docs/decisions/api/effects/durable/0285-a-durable-write-keeps-the-old-files-bits-or-makes-the-file-executable.md
//! [ADR-0286]: https://github.com/crumbkit/crumbkit/blob/main/docs/decisions/api/effects/durable/0286-a-durable-write-takes-its-bytes-from-a-fill-step.md
//! [ADR-0291]: https://github.com/crumbkit/crumbkit/blob/main/docs/decisions/api/effects/durable/0291-a-durable-create-links-a-synced-file-to-a-new-name.md
//! [ADR-0299]: https://github.com/crumbkit/crumbkit/blob/main/docs/decisions/api/effects/durable/0299-a-tool-finds-the-file-a-link-leads-to-for-a-write.md
//! [ADR-0307]: https://github.com/crumbkit/crumbkit/blob/main/docs/decisions/api/effects/durable/private-directories/0307-a-tool-makes-a-directory-that-only-its-owner-can-use.md
//! [ADR-0309]: https://github.com/crumbkit/crumbkit/blob/main/docs/decisions/api/file-reads/0309-a-tool-reads-a-whole-file-only-when-it-fits-a-limit.md
//! [durable files docs]: https://github.com/crumbkit/crumbkit/blob/main/docs/behaviour/durable-files.md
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
