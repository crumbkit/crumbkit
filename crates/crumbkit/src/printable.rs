//! The text that crumbkit prints: `Printable`, the text of a message, which
//! only the functions here make, and JSON in text output (ADR-0271).
//! `escaped` lives in crumbkit-codes.

use std::borrow::Cow;
use std::fmt::{self, Write as _};

use clap::builder::StyledStr;

use crate::sink::role::{Deliver, Message, Role};
use crate::{Lines, Style};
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
pub(crate) struct Printable {
    /// The text, with the escape codes of its styled pieces when `styled`
    /// is set.
    text: String,
    /// Whether [`Printable::styled`] writes a piece's escape codes.
    styled: bool,
}

impl Printable {
    /// Returns an empty text with room for `bytes` bytes.
    pub(crate) fn with_capacity(bytes: usize) -> Self {
        Self::unstyled(String::with_capacity(bytes))
    }

    /// Returns an empty text for a message of the kind `kind` to `sink`,
    /// whose styled pieces carry their styles when `sink` wants styles for
    /// that kind.
    pub(crate) fn for_message(sink: &dyn Deliver, kind: Message) -> Self {
        Self {
            text: String::new(),
            styled: sink.styles(Role::Message(kind)),
        }
    }

    /// Returns `text`, which is escaped, as a text whose later pieces carry
    /// no styles.
    const fn unstyled(text: String) -> Self {
        Self {
            text,
            styled: false,
        }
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
        self.text.push('\n');
    }

    /// Adds `text`, escaped, in `style` when the message carries styles.
    /// The text without its escape codes is the text that a message without
    /// styles holds.
    pub(crate) fn styled(&mut self, style: Style, text: fmt::Arguments<'_>) {
        if !self.styled {
            return self.text(text);
        }
        let ansi = style.ansi();
        // Writing to a `String` never fails.
        let _ = write!(self.text, "{ansi}");
        self.text(text);
        let _ = write!(self.text, "{ansi:#}");
    }

    /// Adds `text`, escaped, without ending the line.
    pub(crate) fn text(&mut self, text: fmt::Arguments<'_>) {
        let start = self.text.len();
        // Writing to a `String` fails only when a value's own `Display`
        // fails, and the text written until then still prints.
        let _ = self.text.write_fmt(text);
        let added = match escaped(&self.text[start..]) {
            Cow::Borrowed(_) => return,
            Cow::Owned(added) => added,
        };
        self.text.truncate(start);
        self.text.push_str(&added);
    }

    /// Adds each line of `lines` with a line feed.
    pub(crate) fn lines(&mut self, lines: &Lines) {
        if let Some(text) = lines.printed() {
            self.text.push_str(text);
            self.text.push('\n');
        }
    }

    /// Returns the question `lines` as a person reads it before the answer:
    /// its lines, then ` [y/N] ` after the last one.
    pub(crate) fn question(lines: &Lines) -> Self {
        Self::unstyled(format!("{} [y/N] ", lines.printed().unwrap_or_default()))
    }

    /// Returns `page`, a help page that clap laid out from the text of the
    /// tool's command tree, with clap's styles when `styled` is set. Its
    /// line feeds and styles are the layout, so nothing in it is escaped.
    pub(crate) fn page(page: &StyledStr, styled: bool) -> Self {
        Self::unstyled(crate::parse::page::rendered(page, styled))
    }

    /// Returns the text that `restyle` returns for this one, which adds
    /// clap's escape codes and changes nothing else.
    pub(crate) fn restyled(&self, restyle: &dyn Fn(&str) -> String) -> Self {
        Self::unstyled(restyle(&self.text))
    }

    /// Reports whether the text is empty.
    pub(crate) const fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    /// Returns the text, which a test compares.
    #[cfg(test)]
    pub(crate) fn as_str(&self) -> &str {
        &self.text
    }

    /// Returns the text as the bytes that a writer takes.
    pub(crate) const fn as_bytes(&self) -> &[u8] {
        self.text.as_bytes()
    }
}
