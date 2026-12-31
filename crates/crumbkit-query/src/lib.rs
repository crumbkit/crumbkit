// The crate docs are the README, so its example runs as a doctest. The
// definitions below come first, so rustdoc uses them for the README's labels
// (ADR-0013).
//! [`parse`]: crate::parse
//! [`Query`]: crate::Query
//! [`Fields`]: crate::Fields
//! [`QueryError`]: crate::QueryError
//! [`ErrorCode`]: crate::ErrorCode
//! [`MAX_CHARS`]: crate::MAX_CHARS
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
