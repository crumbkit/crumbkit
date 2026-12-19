//! The text that crumbkit prints: `escaped`, which returns text as a table
//! cell shows it, and `Printable`, the text of a message, which only the
//! functions here make (ADR-0271).

use std::borrow::Cow;
use std::cmp::Ordering;
use std::fmt::{self, Write as _};

use clap::builder::StyledStr;

use crate::Lines;

#[cfg(test)]
mod tests;

/// Returns `text` as a table cell shows it: on one line, with each control
/// character, each Unicode format character, and U+2028 and U+2029, the line
/// and paragraph separators, in its `char::escape_default` form, such as
/// `\n` or `\u{200b}`. Text without any of them is borrowed unchanged.
///
/// crumbkit applies it to every text except prose, summary lines and bytes,
/// which keep the line feeds that lay them out. A tool passes a name that it
/// did not choose, such as a file name, through it before it writes the name
/// there.
///
/// Format characters are those of Unicode 16.0.
///
/// ```
/// assert_eq!(crumbkit::escaped("a\nb"), r"a\nb");
/// ```
#[must_use]
pub fn escaped(text: &str) -> Cow<'_, str> {
    if !holds_escaped(text) {
        return Cow::Borrowed(text);
    }
    let mut printed = String::with_capacity(text.len() + 1);
    for character in text.chars() {
        if is_escaped(character) {
            printed.extend(character.escape_default());
        } else {
            printed.push(character);
        }
    }
    Cow::Owned(printed)
}

/// Reports whether `text` holds a character that [`escaped`] replaces. A
/// command line that holds one cannot print as a person would type it.
pub(crate) fn holds_escaped(text: &str) -> bool {
    text.chars().any(is_escaped)
}

/// Reports whether [`escaped`] replaces `character` with its escape: a
/// control character is one of general category Cc, a format character is one
/// of general category Cf, and U+2028 and U+2029 are the line and paragraph
/// separators (ADR-0114, ADR-0268).
pub(crate) fn is_escaped(character: char) -> bool {
    character.is_control() || is_format(character) || matches!(character, '\u{2028}' | '\u{2029}')
}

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

/// Reports whether `character` is in Unicode general category Cf, a format
/// character.
fn is_format(character: char) -> bool {
    let point = u32::from(character);
    FORMAT
        .binary_search_by(|&(first, last)| {
            if last < point {
                Ordering::Less
            } else if first > point {
                Ordering::Greater
            } else {
                Ordering::Equal
            }
        })
        .is_ok()
}

/// The code-point ranges of general category Cf in Unicode 16.0, sorted, with
/// the first and last code point of each range.
///
/// RUST-10: the standard library has no test for general category Cf, and a
/// crate of Unicode tables would be a dependency for 21 ranges (ADR-0003).
/// This table is updated by hand from `UnicodeData.txt` when a new Unicode
/// version adds a format character. Until then, a format character added
/// after Unicode 16.0 prints unescaped.
const FORMAT: &[(u32, u32)] = &[
    (0x00AD, 0x00AD),
    (0x0600, 0x0605),
    (0x061C, 0x061C),
    (0x06DD, 0x06DD),
    (0x070F, 0x070F),
    (0x0890, 0x0891),
    (0x08E2, 0x08E2),
    (0x180E, 0x180E),
    (0x200B, 0x200F),
    (0x202A, 0x202E),
    (0x2060, 0x2064),
    (0x2066, 0x206F),
    (0xFEFF, 0xFEFF),
    (0xFFF9, 0xFFFB),
    (0x110BD, 0x110BD),
    (0x110CD, 0x110CD),
    (0x13430, 0x1343F),
    (0x1BCA0, 0x1BCA3),
    (0x1D173, 0x1D17A),
    (0xE0001, 0xE0001),
    (0xE0020, 0xE007F),
];
