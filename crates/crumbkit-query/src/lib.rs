// The crate docs are the README, so its example runs as a doctest. The
// definitions below come first, so rustdoc uses them for the README's labels
// (ADR-0013).
//! [`parse`]: crate::parse
//! [`Query`]: crate::Query
//! [`Fields`]: crate::Fields
//! [`QueryError`]: crate::QueryError
//! [`ErrorCode`]: crate::ErrorCode
//! [`MAX_CHARS`]: crate::MAX_CHARS
//! [`CASES`]: crate::CASES
//! [ADR-0324]: https://github.com/crumbkit/crumbkit/blob/main/docs/decisions/api/queries/0324-the-query-crate.md
#![doc = include_str!("../README.md")]

mod error;
#[cfg(test)]
mod example;
mod fields;
mod parse;
mod query;

pub use crate::error::{ErrorCode, QueryError};
pub use crate::fields::Fields;
pub use crate::parse::{MAX_CHARS, parse};
pub use crate::query::{Part, Query, Span, Term, Value};

/// The shared case file, `cases/search-cases.json`: the inputs that every
/// parser of the syntax must agree on, each with its parts and canonical
/// text or its error codes and spans. A tool's tests read it to check that
/// its own filters and checks keep every case.
pub const CASES: &str = include_str!("../cases/search-cases.json");
