//! One error in a search's text, with its code, span and the sentence that
//! says how to fix it.

use std::fmt;

use serde::{Serialize, Serializer};

use crate::Fields;
use crate::query::Span;

#[cfg(test)]
mod tests;

/// What is wrong with one span of a search's text. [`crate::parse`] gives
/// the first six. A tool's own check after parsing, such as of a value that
/// names nobody, gives [`ErrorCode::Tool`] with the tool's code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ErrorCode {
    /// A `name:` whose name names none of the tool's filters.
    UnknownField,
    /// A quote with no closing quote.
    UnclosedQuote,
    /// A filter with no value, or an empty value in a comma list.
    EmptyValue,
    /// A phrase with nothing between its quotes.
    EmptyPhrase,
    /// A minus with nothing after it.
    NothingToExclude,
    /// More than [`MAX_CHARS`](crate::MAX_CHARS) characters.
    TooLong,
    /// A code that a tool's own check gives, such as `unknown_person`. Like
    /// the other codes, it is snake case and names no tool.
    Tool(&'static str),
}

impl ErrorCode {
    /// Returns the code's spelling, such as `unknown_field`, which names no
    /// tool, so every tool reads the shared case file as it is. A tool
    /// that prefixes its codes adds its prefix when it reports one.
    #[must_use]
    pub const fn text(self) -> &'static str {
        match self {
            Self::UnknownField => "unknown_field",
            Self::UnclosedQuote => "unclosed_quote",
            Self::EmptyValue => "empty_value",
            Self::EmptyPhrase => "empty_phrase",
            Self::NothingToExclude => "nothing_to_exclude",
            Self::TooLong => "too_long",
            Self::Tool(code) => code,
        }
    }
}

/// The JSON of a code is its spelling.
impl Serialize for ErrorCode {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.text())
    }
}

/// One error: its code, the span it covers and one sentence that says how
/// to fix it. `Display` prints the sentence.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct QueryError {
    /// What is wrong.
    pub code: ErrorCode,
    /// Where.
    pub span: Span,
    /// How to fix it, in one sentence.
    pub message: String,
}

impl QueryError {
    /// Returns the error `code` at `span`, fixed as `message` says.
    #[must_use]
    pub fn new(code: ErrorCode, span: Span, message: impl Into<String>) -> Self {
        Self {
            code,
            span,
            message: message.into(),
        }
    }
}

impl fmt::Display for QueryError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for QueryError {}

/// The filters that later versions of the syntax add. An unknown filter
/// with one of these names says that the filter is not there yet.
const LATER: [&str; 8] = [
    "with",
    "title",
    "in",
    "updated",
    "created",
    "responds-to",
    "is",
    "sort",
];

/// The tool's filters as the sentence of an unknown filter lists them, such
/// as `type:, from: or path:`.
pub(crate) fn listed<F: Fields>() -> String {
    let names: Vec<String> = F::ALL
        .iter()
        .map(|field| format!("{}:", field.name()))
        .collect();
    match names.split_last() {
        None => String::new(),
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} or {last}", rest.join(", ")),
    }
}

/// The sentence for an unknown filter called `name`.
fn unknown_field<F: Fields>(name: &str) -> String {
    let lower = name.to_ascii_lowercase();
    let hint = format!(
        "use {}, or put the text in quotes to search for it.",
        listed::<F>()
    );
    if LATER.contains(&lower.as_str()) {
        return format!("There is no filter called {name} yet; {hint}");
    }
    let closest = F::ALL
        .iter()
        .map(|field| (strsim::levenshtein(&lower, field.name()), *field))
        .min_by_key(|(edits, _)| *edits);
    match closest {
        Some((edits, field)) if edits <= 2 => format!(
            "There is no filter called {name}; did you mean {}?",
            field.name()
        ),
        _ => format!("There is no filter called {name}; {hint}"),
    }
}

/// The error `code` at `span`, with the sentence that fixes it. `field` is
/// the filter whose value is empty, and `name` the unknown filter's name.
pub(crate) fn message<F: Fields>(
    code: ErrorCode,
    span: Span,
    field: Option<F>,
    name: &str,
) -> QueryError {
    let sentence = match code {
        ErrorCode::UnknownField => unknown_field::<F>(name),
        ErrorCode::UnclosedQuote => {
            "This quote is not closed; add \" after the last word of the phrase.".to_owned()
        }
        ErrorCode::EmptyValue => {
            let filter = field.map_or(name, |field| field.name());
            match field.and_then(Fields::needs) {
                Some(needs) => format!("{filter} needs {needs}."),
                None => format!("{filter} needs a value after its colon; add one, or remove the filter."),
            }
        }
        ErrorCode::EmptyPhrase => {
            "This phrase is empty; put words between the quotes, or remove them.".to_owned()
        }
        ErrorCode::NothingToExclude => "This minus excludes nothing; put it right before a word, a phrase or a filter, or remove it.".to_owned(),
        ErrorCode::TooLong => format!(
            "A search holds at most {} characters; remove the text from here on.",
            crate::MAX_CHARS
        ),
        // `parse` never gives a tool's code, and a tool builds its own
        // errors with `QueryError::new`, so no caller reaches this arm. It
        // exists because a match on `ErrorCode` covers every code.
        ErrorCode::Tool(_) => {
            "The tool refused this part of the search; change it or remove it.".to_owned()
        }
    };
    QueryError::new(code, span, sentence)
}
