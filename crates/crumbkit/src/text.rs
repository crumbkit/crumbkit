//! Small text helpers that tools write by hand: hex digits, the line of a
//! byte offset, and a TOML parse error in one line.

use std::fmt::Write as _;

#[cfg(test)]
mod tests;

/// Returns `bytes` as lowercase hex, two digits for each byte, such as
/// `"0fa0"` for `[0x0f, 0xa0]`.
#[must_use]
pub fn hex(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(2 * bytes.len());
    for byte in bytes {
        // Writing to a `String` cannot fail.
        let _ = write!(text, "{byte:02x}");
    }
    text
}

/// Returns the line of `text` that the byte `offset` falls on, counted
/// from 1: one more than the number of newlines before `offset`.
///
/// An offset inside a character counts the newlines before it, and an
/// offset past the end counts every newline, so it gives the line after
/// a final newline. A parser's error span, which counts bytes, gives its
/// line this way.
#[must_use]
pub fn line_of(text: &str, offset: usize) -> usize {
    let before = text.as_bytes().get(..offset).unwrap_or(text.as_bytes());
    // The pieces between newlines are one more than the newlines.
    before.split(|&byte| byte == b'\n').count()
}

/// A TOML parse error in one line, with the line and column where it
/// starts.
///
/// Its `Display` is the message followed by ` at line <line> column
/// <column>`, or the message alone when the error has no position.
///
/// The message is toml's own, which can quote part of the text, such as
/// a value that does not parse. A tool that parses a file that may hold a
/// secret does not show the message.
#[cfg(feature = "toml")]
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TomlProblem {
    /// toml's message, with each run of whitespace, newlines too, written
    /// as one space and no space at either end.
    pub message: String,
    /// The line where the error starts, counted from 1, when toml gives a
    /// position.
    pub line: Option<usize>,
    /// The column where the error starts, in characters counted from 1,
    /// when toml gives a position.
    pub column: Option<usize>,
}

#[cfg(feature = "toml")]
impl std::fmt::Display for TomlProblem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)?;
        if let (Some(line), Some(column)) = (self.line, self.column) {
            write!(f, " at line {line} column {column}")?;
        }
        Ok(())
    }
}

/// Returns `error`, which toml gave for `text`, as a [`TomlProblem`]: its
/// message in one line, and the line and column where its span starts.
///
/// toml's own `Display` spreads over several lines with an excerpt of the
/// file. A tool that reports a refusal in one line, such as in a log or a
/// failure's message, takes this in its place.
#[cfg(feature = "toml")]
#[must_use]
pub fn toml_problem(text: &str, error: &toml::de::Error) -> TomlProblem {
    problem_at(text, error.message(), error.span())
}

/// Returns the [`TomlProblem`] of `message` at the start of `span` in
/// `text`.
#[cfg(feature = "toml")]
fn problem_at(text: &str, message: &str, span: Option<std::ops::Range<usize>>) -> TomlProblem {
    let message = message.split_whitespace().collect::<Vec<_>>().join(" ");
    let Some(span) = span else {
        return TomlProblem {
            message,
            line: None,
            column: None,
        };
    };
    let before = text.as_bytes().get(..span.start).unwrap_or(text.as_bytes());
    let line_start = before
        .iter()
        .rposition(|&byte| byte == b'\n')
        .map_or(0, |newline| newline + 1);
    let column = String::from_utf8_lossy(before.get(line_start..).unwrap_or_default())
        .chars()
        .count()
        + 1;
    TomlProblem {
        message,
        line: Some(line_of(text, span.start)),
        column: Some(column),
    }
}
