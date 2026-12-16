//! `Lines`, the text of a note or a question (ADR-0271).

use std::borrow::Cow;

use crate::printable::escaped;

#[cfg(test)]
mod tests;

/// The labels that start a line of crumbkit's own text output.
const LABELS: [&str; 9] = [
    "Next:", "error:", "usage:", "key:", "cause:", "at:", "help:", "code:", "url:",
];

/// The text of a note or a question, as [`Listing::note`](crate::Listing::note)
/// and [`Run::confirm_lines`](crate::Run::confirm_lines) take it.
///
/// A string is one line. A list from [`Lines::new`] prints one line for each
/// item, an empty item prints a blank line, and an empty list prints nothing.
/// A tool passes a list in place of one string joined with line feeds.
///
/// Each line prints as [`escaped`](crate::escaped) returns it, so a line feed
/// inside a string or an item prints as `\n`. A line that starts with a label
/// that crumbkit prints, such as `Next:` or `help:`, prints after `note: `.
///
/// ```
/// use crumbkit::{Lines, Prose};
///
/// let note = Lines::new(["Read from books.toml.", "Book 3 is on loan."]);
/// let prose = Prose::<_>::new("Two books.").note(note);
/// assert_eq!(prose.get_note(), Some("Read from books.toml.\nBook 3 is on loan."));
///
/// assert_eq!(Lines::from("a\nb"), Lines::new([r"a\nb"]));
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lines {
    /// The lines as they print, separated by line feeds, or `None` when
    /// there are none.
    printed: Option<String>,
}

impl Lines {
    /// Returns one line for each of `items`, such as an array or a `Vec` of
    /// strings.
    pub fn new<T: Into<String>>(items: impl IntoIterator<Item = T>) -> Self {
        let mut items = items.into_iter().map(|item| line(item.into()));
        let printed = items.next().map(|mut printed| {
            for item in items {
                printed.push('\n');
                printed.push_str(&item);
            }
            printed
        });
        Self { printed }
    }

    /// Returns the lines as they print, separated by line feeds and without
    /// one at the end, or `None` when there are no lines.
    pub(crate) fn printed(&self) -> Option<&str> {
        self.printed.as_deref()
    }
}

/// Returns `text` as one line of a note or a question prints: escaped, and
/// after `note: ` when it starts with a label of crumbkit, with or without
/// spaces before the label.
fn line(text: String) -> String {
    let text = match escaped(&text) {
        Cow::Borrowed(_) => text,
        Cow::Owned(escaped) => escaped,
    };
    let start = text.trim_start();
    if LABELS.iter().any(|label| start.starts_with(label)) {
        format!("note: {text}")
    } else {
        text
    }
}

/// Returns `text` as one line. A note takes every type that converts into a
/// `String`, such as `&str`, `String`, `Cow<str>` and `char`.
impl<T: Into<String>> From<T> for Lines {
    fn from(text: T) -> Self {
        Self::new([text])
    }
}
