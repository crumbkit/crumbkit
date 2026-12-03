// The crate docs are the README, so its example runs as a doctest. The README
// links to files in the repository, which work on GitHub. The definitions below
// come first, so rustdoc uses them for the same labels (ADR-0013). The README
// example reads a document and names items of every feature, so the README is
// the crate docs only in a build with `run`; docs.rs builds with every feature.
#![cfg_attr(feature = "run", doc = "[`Failure`]: crate::failure::Failure")]
#![cfg_attr(feature = "run", doc = "[`Recovery`]: crate::failure::Recovery")]
#![cfg_attr(feature = "run", doc = "[`Reported`]: crate::Reported")]
#![cfg_attr(feature = "run", doc = "[`Nullable`]: crate::Nullable")]
#![cfg_attr(feature = "run", doc = "[`reported`]: crate::reported")]
#![cfg_attr(feature = "run", doc = "[`Data`]: crate::Data")]
#![cfg_attr(feature = "run", doc = "[`Envelope`]: crate::Envelope")]
#![cfg_attr(feature = "run", doc = "[`Answer`]: crate::Answer")]
#![cfg_attr(feature = "run", doc = "[`read`]: crate::read()")]
#![cfg_attr(feature = "run", doc = "[`read_failure`]: crate::read_failure")]
#![cfg_attr(feature = "run", doc = "[`read_bare`]: crate::read_bare")]
#![cfg_attr(feature = "run", doc = "[`run_tool`]: crate::run_tool")]
#![cfg_attr(feature = "run", doc = include_str!("../README.md"))]
#![cfg_attr(
    not(feature = "run"),
    doc = "crumbkit-client reads another crumbkit tool's `--json` output into typed results. This build has the failure types in [`failure`] and the field readers in [`reported`]; the `envelope` and `run` features add the document readers, and docs.rs shows the crate with every feature."
)]

pub mod failure;
mod id;
pub mod reported;

pub use crate::failure::FieldError;
pub use crate::id::{SchemaId, ToolId};
pub use crate::reported::{Missing, Nullable, Reported};

#[cfg(feature = "envelope")]
mod envelope;
#[cfg(feature = "envelope")]
mod read;
#[cfg(feature = "run")]
mod run;

#[cfg(feature = "envelope")]
pub use crate::envelope::{
    Answer, Batch, Cut, Data, Envelope, Extras, IgnoredSummary, List, Listing, Next, NextCommand,
    NoSummary, Prose, Single, Total,
};
#[cfg(feature = "envelope")]
pub use crate::read::{Answered, Exit, ToolError, Unreadable, read, read_bare, read_failure};
#[cfg(feature = "run")]
pub use crate::run::{STDERR_TAIL, STDOUT_LIMIT, ToolCall, run_tool};
