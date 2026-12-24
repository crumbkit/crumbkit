//! `escaped`, which returns text as a table cell shows it, and the test for
//! the characters it replaces (ADR-0271).

use std::borrow::Cow;
use std::cmp::Ordering;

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
/// assert_eq!(crumbkit_codes::escaped("a\nb"), r"a\nb");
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
#[must_use]
pub fn holds_escaped(text: &str) -> bool {
    text.chars().any(is_escaped)
}

/// Reports whether [`escaped`] replaces `character` with its escape: a
/// control character is one of general category Cc, a format character is one
/// of general category Cf, and U+2028 and U+2029 are the line and paragraph
/// separators (ADR-0114, ADR-0268).
#[must_use]
pub fn is_escaped(character: char) -> bool {
    character.is_control() || is_format(character) || matches!(character, '\u{2028}' | '\u{2029}')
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
