// The crate docs are the README, so its example runs as a doctest. The README
// links to files in the repository, which work on GitHub. The definitions below
// come first, so rustdoc uses them for the same labels (ADR-0013).
//! [`Run`]: crate::Run
//! [`finish`]: crate::finish
//! [`Row`]: crate::Row
//! [`Document`]: crate::Document
//! [`Listing`]: crate::Listing
//! [`Page`]: crate::Page
//! [`Batch`]: crate::Batch
//! [`Prose`]: crate::Prose
//! [`Shown`]: crate::Shown
//! [`Elapsed`]: crate::Elapsed
//! [`Sink`]: crate::Sink
//! [`Failure`]: crate::Failure
//! [`Recovery`]: crate::Recovery
//! [`Code`]: crate::Code
//! [`CodeBuf`]: crate::CodeBuf
//! [`Spelling`]: crate::Spelling
//! [`Error`]: crate::Error
//! [`parse`]: crate::parse()
//! [`help`]: crate::help
//! [`Call`]: crate::Call
//! [`commands`]: crate::commands
//! [`fetch_each`]: crate::fetch_each
//! [`events`]: crate::events
//! [crumbkit-usage]: https://github.com/crumbkit/crumbkit/blob/main/crates/crumbkit-usage/README.md
//! [`schemas`]: crate::schemas
//! [`trace`]: crate::trace
//! [tutorial]: https://github.com/crumbkit/crumbkit/blob/main/docs/tutorial.md
//! [golden files]: https://github.com/crumbkit/crumbkit/tree/main/examples/shelf/tests/golden
//! [crumbkit-test]: https://github.com/crumbkit/crumbkit/blob/main/crates/crumbkit-test/README.md
//! [crumbkit-derive]: https://github.com/crumbkit/crumbkit/blob/main/crates/crumbkit-derive/README.md
//! [crumbkit-child]: https://github.com/crumbkit/crumbkit/blob/main/crates/crumbkit-child/README.md
//! [behaviour docs]: https://github.com/crumbkit/crumbkit/blob/main/docs/behaviour/README.md
// The README's example derives `Row`, so crumbkit's doctests run with the
// `derive` feature.
#![doc = include_str!("../README.md")]
// docs.rs builds the docs on nightly with `--cfg docsrs`, and rustdoc's
// `doc_cfg` feature labels each item behind a cargo feature with its name.
#![cfg_attr(docsrs, feature(doc_cfg))]
#![cfg_attr(test, allow(clippy::disallowed_methods, reason = "BASE-5: test code"))]

mod age;
pub mod agent;
#[cfg(test)]
mod answered;
mod batch;
mod bytes;
mod call;
pub mod codes;
pub mod commands;
mod complete;
#[cfg(feature = "complete")]
pub mod completion;
#[cfg(test)]
mod conforms;
mod document;
mod elapsed;
pub mod events;
mod exit;
mod expect;
mod failure;
mod fetch;
#[cfg(test)]
mod field;
pub mod files;
pub mod help;
#[cfg(feature = "interrupt")]
pub mod interrupt;
mod lazy;
mod lines;
mod listing;
mod output;
mod page;
mod parse;
pub mod pick;
mod printable;
mod prose;
pub mod queries;
mod quoted;
mod refusal;
mod row;
pub mod schemas;
mod sink;
mod step;
mod stream;
mod style;
mod text;
pub mod tool;
#[cfg(test)]
mod tool_name;
pub mod trace;
#[cfg(test)]
mod twins;
mod units;
mod view;

pub use crate::age::Age;
pub use crate::batch::Batch;
pub use crate::bytes::Bytes;
pub use crate::call::RenderCall;
#[cfg(feature = "complete")]
pub use crate::complete::{
    complete, complete_to, complete_with, complete_with_words, declare_completion_variable,
};
pub use crate::document::{Document, Envelope};
pub use crate::elapsed::Elapsed;
pub use crate::expect::Expect;
pub use crate::fetch::fetch_each;
pub use crate::lazy::Lazy;
pub use crate::lines::Lines;
pub use crate::listing::{Listing, NoSummary, Total};
pub use crate::output::{
    DryRun, JsonLayout, Room, Run, Streaming, ViewFlags, Yes, finish, finish_to, stream, stream_to,
};
pub use crate::page::{Page, TEXT_ROWS};
pub use crate::parse::reach::reach;
// crumbkit-test walks a tool's tree with each lazy group expanded.
#[doc(hidden)]
pub use crate::parse::reach::expanded_clone;
pub use crate::parse::walk::command_path;
pub use crate::parse::{
    Printed, Refused, Stop, Unparsed, parse, parse_from, parse_to, try_parse_to,
};
pub use crate::pick::no_input::NoInput;
// crumbkit-test reads a printed failure's steps through this type.
#[doc(hidden)]
pub use crate::output::failure::RecoveryStep;
pub use crate::prose::Prose;
pub use crate::quoted::{Quoted, QuotedPath};
pub use crate::row::{
    Children, Headed, Line, NoRow, Problem, Row, RowReports, Rows, Shape, Warning,
};
// The code of `#[derive(Row)]` calls this to splice a flattened field's columns.
#[doc(hidden)]
pub use crate::row::{__row_columns, __text_columns};
pub use crate::sink::Sink;
pub use crate::step::Step;
pub use crate::stream::Stream;
pub use crate::style::Style;
#[cfg(feature = "toml")]
pub use crate::text::{TomlProblem, toml_problem};
pub use crate::text::{hex, line_of};
pub use crate::tool::Tool;
pub use crate::units::{Size, parse_duration};
// The failure model, the codes, the calls and the names that compile without
// clap live in crumbkit-codes, and crumbkit re-exports each at the path it had
// before the split, so a tool's imports do not change (ADR-0284).
pub use crumbkit_codes::{
    AsFailure, Call, CallArg, CallError, CallTarget, Code, CodeBuf, Error, Failure, Field,
    FieldValue, Program, Recovery, RuntimeCodeError, Segment, Shown, Spelling, Then, ToolName,
    escaped, shown,
};
/// Writes the [`Row`] impl of a struct with named fields from `#[row(...)]`
/// attributes on its fields. The `derive` feature adds it, and
/// crumbkit-derive documents its attributes.
#[cfg(feature = "derive")]
pub use crumbkit_derive::Row;

/// The schemars crate that crumbkit builds against, so a tool can name
/// `crumbkit::schemars::{Schema, json_schema}` without a schemars
/// dependency of its own.
///
/// The `JsonSchema` bound on a result already makes schemars' major version
/// part of crumbkit's API, so a new major version of schemars is a breaking
/// release of crumbkit with or without this re-export.
///
/// crumbkit turns on no schemars feature in its default build, so
/// `#[derive(JsonSchema)]` through this path works only when some crate in
/// the build turns on schemars' `derive` feature, and it then needs
/// `#[schemars(crate = "crumbkit::schemars")]`. A tool that derives
/// `JsonSchema` for its results keeps its own schemars dependency with
/// `derive`, as the README shows.
pub use schemars;

/// The serde crate that crumbkit builds against, so a tool can name
/// `crumbkit::serde::Serializer` in an override of [`Shown::json`] without a
/// serde dependency of its own, and so [`shown!`] names serde through
/// crumbkit.
///
/// The `Serialize` bound on a result already makes serde's major version
/// part of crumbkit's API, as the `JsonSchema` bound does for schemars.
///
/// crumbkit turns on no serde feature in its default build, so
/// `#[derive(Serialize)]` through this path works only when some crate in
/// the build turns on serde's `derive` feature, and it then needs
/// `#[serde(crate = "crumbkit::serde")]`. A tool that derives `Serialize`
/// for its rows keeps its own serde dependency with `derive`, as the README
/// shows.
pub use serde;
