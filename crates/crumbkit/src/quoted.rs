//! Untrusted text and paths as a message quotes them: in backticks when they
//! are name-shaped, and as the words `(not quoted)` otherwise (ADR-0263).

use std::fmt;
use std::path::{Component, Path};

use schemars::{JsonSchema, Schema, SchemaGenerator};
use serde::Serializer;

use crate::Shown;

#[cfg(test)]
mod tests;

/// The most bytes of a name that a message quotes.
const MOST_NAME_BYTES: usize = 32;

/// The most bytes of a path that a message quotes, the bound of a Unix
/// socket path on macOS.
const MOST_PATH_BYTES: usize = 104;

/// The words that a message prints in place of text that is not name-shaped.
const NOT_QUOTED: &str = "(not quoted)";

/// Text from outside the tool, such as a name in a manifest or a value on the
/// command line, as a message or a failure's field quotes it.
///
/// A person can write a secret where a name belongs, such as an `op://`
/// reference or a token, and a refusal that quotes the text then prints the
/// secret. `Quoted` prints the text only when it is name-shaped: 1 to 32
/// bytes that are all lowercase ASCII letters, digits, `-`, `_` and `.`, such
/// as `api-server` or `postgres.16`, or all uppercase ASCII letters, digits
/// and `_`, such as `RUST_LOG`. Any other text prints as the words
/// `(not quoted)`, so the message's other fields say where the text is
/// without printing it.
///
/// The rule withholds every text with a control character, a `:`, `/`, `@`,
/// `?`, `#` or a space, so no secret reference and no URL with user
/// information prints. It withholds text that mixes upper and lower case or
/// is longer than 32 bytes, which most tokens do. A character rule cannot
/// tell every token from a name: a token of at most 32 bytes in one case
/// still prints, such as a 32-digit lowercase hex key or a 20-byte uppercase
/// access key id.
///
/// `Debug` prints what `Display` prints, so `{:?}` cannot print the text
/// either. `Quoted` implements [`Shown`]: its JSON form is the text as a
/// string when it prints and `null` otherwise, so a failure's
/// [`Field::shown`](crate::Field::shown) follows the same rule as its
/// message. [`Quoted::is_quotable`] lets a tool choose a sentence that does
/// not need the text.
///
/// ```
/// use crumbkit::Quoted;
///
/// assert_eq!(Quoted::new("api-server").to_string(), "`api-server`");
/// assert_eq!(Quoted::new("op://vault/item/field").to_string(), "(not quoted)");
/// assert_eq!(serde_json::to_string(&Quoted::new("op://vault/item/field")).unwrap(), "null");
/// ```
// The type deliberately does less than a quoting function that truncates,
// escapes or masks text and prints the rest. It prints the whole text or
// none of it, because a mask cannot recognise a password that has no known
// shape. A tool that must show more of the text, such as its first bytes,
// writes its own type with that rule and its own review (ADR-0263).
#[derive(Clone, Copy)]
#[must_use]
pub struct Quoted<'a> {
    text: &'a str,
}

impl<'a> Quoted<'a> {
    /// Returns `text` as a message quotes it.
    pub const fn new(text: &'a str) -> Self {
        Self { text }
    }

    /// Reports whether the text is name-shaped, so that it prints.
    #[must_use]
    pub fn is_quotable(&self) -> bool {
        name_shaped(self.text)
    }
}

impl fmt::Display for Quoted<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_quotable() {
            write!(formatter, "`{}`", self.text)
        } else {
            formatter.write_str(NOT_QUOTED)
        }
    }
}

impl fmt::Debug for Quoted<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, formatter)
    }
}

impl Shown for Quoted<'_> {
    fn json<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if self.is_quotable() {
            serializer.serialize_str(self.text)
        } else {
            serializer.serialize_none()
        }
    }

    fn schema(generator: &mut SchemaGenerator) -> Schema {
        <Option<String> as JsonSchema>::json_schema(generator)
    }
}

crate::shown!(Quoted<'_>);

/// A path from outside the tool, such as a file that a manifest names, as a
/// message or a failure's field quotes it.
///
/// The path prints in backticks when it holds at most 104 bytes and each of
/// its names is name-shaped as [`Quoted`] describes, such as
/// `cli/starmap.toml` or `/data`. A root, `.` and `..` count as name-shaped.
/// Any other path, and an empty path, prints as the words `(not quoted)`, so
/// a URL or a secret reference written where a path belongs never prints.
/// The rule judges each name on its own, so a path whose names are each
/// name-shaped prints even when the names together spell a token, such as a
/// 96-byte hex token split into three names by `/`, up to 104 bytes.
///
/// `Debug` prints what `Display` prints, and the JSON form is the path as a
/// string when it prints and `null` otherwise.
///
/// ```
/// use std::path::Path;
///
/// use crumbkit::QuotedPath;
///
/// assert_eq!(QuotedPath::new(Path::new("cli/starmap.toml")).to_string(), "`cli/starmap.toml`");
/// assert_eq!(QuotedPath::new(Path::new("/u:pass@host/x")).to_string(), "(not quoted)");
/// ```
// The type deliberately prints the whole path or none of it, for the reason
// that `Quoted` gives. A Windows path prefix such as `C:` is never
// name-shaped, so a Windows path that starts with one never prints.
#[derive(Clone, Copy)]
#[must_use]
pub struct QuotedPath<'a> {
    path: &'a Path,
}

impl<'a> QuotedPath<'a> {
    /// Returns `path` as a message quotes it.
    pub const fn new(path: &'a Path) -> Self {
        Self { path }
    }

    /// Reports whether the path prints: it holds at most 104 bytes and each
    /// of its names is name-shaped.
    #[must_use]
    pub fn is_quotable(&self) -> bool {
        self.path.as_os_str().len() <= MOST_PATH_BYTES
            && self.path.components().next().is_some()
            && self.path.components().all(|component| match component {
                Component::Normal(name) => name.to_str().is_some_and(name_shaped),
                Component::RootDir | Component::CurDir | Component::ParentDir => true,
                Component::Prefix(_) => false,
            })
    }

    /// Returns the path as text when it prints.
    fn text(&self) -> Option<&'a str> {
        // A quotable path's names are all ASCII, so the conversion succeeds
        // whenever the check holds.
        self.is_quotable().then(|| self.path.to_str()).flatten()
    }
}

impl fmt::Display for QuotedPath<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.text() {
            Some(text) => write!(formatter, "`{text}`"),
            None => formatter.write_str(NOT_QUOTED),
        }
    }
}

impl fmt::Debug for QuotedPath<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, formatter)
    }
}

impl Shown for QuotedPath<'_> {
    fn json<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self.text() {
            Some(text) => serializer.serialize_str(text),
            None => serializer.serialize_none(),
        }
    }

    fn schema(generator: &mut SchemaGenerator) -> Schema {
        <Option<String> as JsonSchema>::json_schema(generator)
    }
}

crate::shown!(QuotedPath<'_>);

/// Reports whether `text` is name-shaped: 1 to 32 bytes that are all
/// lowercase ASCII letters, digits, `-`, `_` and `.`, or all uppercase ASCII
/// letters, digits and `_`.
fn name_shaped(text: &str) -> bool {
    let lower = |byte: u8| {
        byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'-' | b'_' | b'.')
    };
    let upper = |byte: u8| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_';
    !text.is_empty()
        && text.len() <= MOST_NAME_BYTES
        && (text.bytes().all(lower) || text.bytes().all(upper))
}
