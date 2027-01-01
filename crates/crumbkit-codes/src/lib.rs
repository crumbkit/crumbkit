// The crate docs are the README, so its example runs as a doctest. The example
// derives `Failure`, so the README is the crate docs only with the `derive`
// feature, which docs.rs turns on.
#![cfg_attr(feature = "derive", doc = include_str!("../README.md"))]
#![cfg_attr(
    not(feature = "derive"),
    doc = "crumbkit's failure model without clap. The `derive` feature adds the README's example."
)]
// docs.rs builds the docs on nightly with `--cfg docsrs`, and rustdoc's
// `doc_cfg` feature labels each item behind a cargo feature with its name.
#![cfg_attr(docsrs, feature(doc_cfg))]

mod call;
mod code;
mod escaped;
mod failure;
mod field;
mod program;
mod quote;
#[cfg(feature = "miette")]
mod report;
mod segment;
pub mod shown;
mod text_type;
mod tool_name;
mod unclassified;

pub use crate::call::{Call, CallArg, CallError, CallTarget};
pub use crate::code::{Code, CodeBuf, RuntimeCodeError, Segment, Spelling};
pub use crate::escaped::escaped;
pub use crate::failure::{AsFailure, Error, Failure, REPORT_UNCHECKED, Recovery, Then};
pub use crate::field::{Field, FieldValue};
pub use crate::program::Program;
pub use crate::quote::quote;
pub use crate::shown::Shown;
pub use crate::tool_name::ToolName;
// crumbkit reads these across the crate boundary: the characters that
// `escaped` replaces, the segment rules that its own names follow, the reason
// of an unclassified failure, and the trait that renames its documents.
#[doc(hidden)]
pub use crate::escaped::{holds_escaped, is_escaped};
#[doc(hidden)]
pub use crate::failure::NO_ADVICE;
#[doc(hidden)]
pub use crate::segment::{is_code_segment, is_component, is_segment};
#[doc(hidden)]
pub use crate::tool_name::Renamed;
/// Writes the [`Failure`] impl and the `CODES` list of an enum or a struct
/// from `#[failure(...)]` attributes. The `derive` feature adds it. A crate
/// that depends on crumbkit-codes and not on crumbkit writes
/// `#[failure(crate = ::crumbkit_codes)]` on the type, and crumbkit-derive
/// documents the other attributes.
#[cfg(feature = "derive")]
pub use crumbkit_derive::Failure;

/// The schemars crate that crumbkit-codes builds against, which the code of
/// [`shown!`] names.
pub use schemars;

/// The serde crate that crumbkit-codes builds against, which the code of
/// [`shown!`] names.
pub use serde;
