//! The text that crumbkit prints: `Printable`, the text of a message, which
//! only the functions here make, and JSON in text output (ADR-0271).
//! `escaped` lives in crumbkit-codes.

use std::borrow::Cow;
use std::fmt::{self, Write as _};

use clap::builder::StyledStr;

use crate::Lines;
pub(crate) use crumbkit_codes::{escaped, holds_escaped, is_escaped};

#[cfg(test)]
mod tests;

/// Returns `json`, one line of compact JSON, with each character that
/// [`escaped`] replaces as JSON's own `\u` escape, such as `\u2028`, so a
/// JSON reader reads the same value back. A character above U+FFFF takes two
/// escapes, its UTF-16 surrogates. JSON already escapes the control
/// characters below U+0020, and the others stand only inside strings, where
/// the escape is valid.
pub(crate) fn escaped_json(json: String) -> String {
    if !holds_escaped(&json) {
        return json;
    }
    let mut printed = String::with_capacity(json.len() + 6);
    for character in json.chars() {
        if is_escaped(character) {
            for unit in character.encode_utf16(&mut [0; 2]) {
                // Writing to a `String` never fails.
                let _ = write!(printed, "\\u{unit:04x}");
            }
        } else {
            printed.push(character);
        }
    }
    printed
}

/// The text of a message, which the sink writes to the error writer. Only
/// the functions of this module make one, and each escapes what it adds, so
/// a message reaches the sink escaped.
///
/// The two exceptions hold no text of a result: [`Printable::page`] takes a
/// help page as clap rendered it, and [`Printable::restyled`] adds clap's
/// styles to text that was escaped before.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Printable(String);

impl Printable {
    /// Returns an empty text with room for `bytes` bytes.
    pub(crate) fn with_capacity(bytes: usize) -> Self {
        Self(String::with_capacity(bytes))
    }

    /// Returns `text` as one escaped line with its line feed.
    pub(crate) fn of_line(text: fmt::Arguments<'_>) -> Self {
        let mut printable = Self::default();
        printable.line(text);
        printable
    }

    /// Adds `text` as one line: escaped, and then a line feed.
    pub(crate) fn line(&mut self, text: fmt::Arguments<'_>) {
        self.text(text);
        self.0.push('\n');
    }

    /// Adds `text`, escaped, without ending the line.
    pub(crate) fn text(&mut self, text: fmt::Arguments<'_>) {
        let start = self.0.len();
        // Writing to a `String` fails only when a value's own `Display`
        // fails, and the text written until then still prints.
        let _ = self.0.write_fmt(text);
        let added = match escaped(&self.0[start..]) {
            Cow::Borrowed(_) => return,
            Cow::Owned(added) => added,
        };
        self.0.truncate(start);
        self.0.push_str(&added);
    }

    /// Adds each line of `lines` with a line feed.
    pub(crate) fn lines(&mut self, lines: &Lines) {
        if let Some(text) = lines.printed() {
            self.0.push_str(text);
            self.0.push('\n');
        }
    }

    /// Returns the question `lines` as a person reads it before the answer:
    /// its lines, then ` [y/N] ` after the last one.
    pub(crate) fn question(lines: &Lines) -> Self {
        Self(format!("{} [y/N] ", lines.printed().unwrap_or_default()))
    }

    /// Returns `page`, a help page that clap laid out from the text of the
    /// tool's command tree, with clap's styles when `styled` is set. Its
    /// line feeds and styles are the layout, so nothing in it is escaped.
    pub(crate) fn page(page: &StyledStr, styled: bool) -> Self {
        Self(crate::parse::page::rendered(page, styled))
    }

    /// Returns the text that `restyle` returns for this one, which adds
    /// clap's escape codes and changes nothing else.
    pub(crate) fn restyled(&self, restyle: &dyn Fn(&str) -> String) -> Self {
        Self(restyle(&self.0))
    }

    /// Reports whether the text is empty.
    pub(crate) const fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Returns the text, which a test compares.
    #[cfg(test)]
    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }

    /// Returns the text as the bytes that a writer takes.
    pub(crate) const fn as_bytes(&self) -> &[u8] {
        self.0.as_bytes()
    }
}
