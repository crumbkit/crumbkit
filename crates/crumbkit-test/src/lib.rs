//! [`check_cli`]: crate::check_cli
//! [`check_mounts`]: crate::check_mounts
//! [`check_document_ids`]: crate::check_document_ids
//! [`check_names`]: crate::check_names
//! [`check_listings`]: crate::check_listings
//! [`check_skill`]: crate::check_skill
//! [`check_released_shapes`]: crate::check_released_shapes
#![doc = include_str!("../README.md")]
#![cfg_attr(test, allow(clippy::disallowed_methods, reason = "test code"))]

mod documents;
mod goldens;
mod listings;
mod names;
mod released;
mod schemas;
mod skill;
mod tree;

use clap::Command;
use crumbkit::Tool;

pub use crate::documents::{check_document_ids, check_mounts};
pub use crate::listings::check_listings;
pub use crate::names::check_names;
pub use crate::released::check_released_shapes;
pub use crate::skill::check_skill;

/// Runs the four fast, zero-golden in-process CLI checks:
/// [`check_mounts`], [`check_document_ids`], [`check_names`], and
/// [`check_listings`].
///
/// # Panics
///
/// Panics if any of the four checks finds a problem.
pub fn check_cli(command: &Command, tool: &Tool) {
    check_mounts(command, tool);
    check_document_ids(command, tool);
    check_names(command);
    check_listings(command, &[]);
}
