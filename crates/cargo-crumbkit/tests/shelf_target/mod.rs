//! The target directory that the end-to-end tests of `docs`, `weigh` and
//! `tool-skill` share for their cargo builds of shelf, and the lock that
//! keeps those tests from overlapping.
//!
//! These commands build shelf with shelf's own features, so a build in the
//! workspace's target directory would replace the shelf binary that other
//! tests run, and Windows cannot replace a running executable. They build
//! in one directory of their own instead, so that shelf compiles once.
//!
//! Every cargo build replaces `debug/shelf` in that directory, even when
//! nothing changed: cargo removes the file and links the new one. Cargo's
//! own lock covers only the build, so a test that starts shelf after its
//! build has ended can find the file missing while another test's build
//! replaces it. Each test therefore holds [`lock`] from its first build to
//! its last run of shelf.

use std::path::Path;
use std::time::{Duration, Instant};

use crumbkit_durable::{LockError, PathLock};

/// The target directory of the cargo builds of shelf in these tests.
pub(crate) const TARGET_DIR: &str = concat!(env!("CARGO_TARGET_TMPDIR"), "/weigh");

/// The lock file beside [`TARGET_DIR`].
const LOCK: &str = concat!(env!("CARGO_TARGET_TMPDIR"), "/weigh.lock");

/// How long a test waits for the lock. The tests that hold it run one after
/// another, and the first of them compiles shelf. A test that waits longer
/// fails and names the lock file, well before CI's macOS job reaches its
/// 25-minute limit, so a hung holder shows as a lock failure.
const WAIT: Duration = Duration::from_secs(10 * 60);

/// Waits until no other test uses [`TARGET_DIR`] and returns the lock,
/// which the test keeps until it no longer builds or starts shelf.
pub(crate) fn lock() -> Result<PathLock, LockError> {
    PathLock::acquire(Path::new(LOCK), Instant::now() + WAIT)
}
