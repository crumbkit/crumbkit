//! The ids of the documents a reader expects and of the tool that prints
//! them.

use std::fmt;

#[cfg(test)]
mod tests;

/// The id of a document a reader expects, such as `shelf/books-list/v1`.
///
/// The id has the same rules as crumbkit's `Document::new`, and
/// [`SchemaId::new`] checks them while the compiler evaluates a constant.
/// The rules are a second copy of crumbkit's, because this crate depends on
/// no other crumbkit crate in its default build; a test checks that both
/// copies accept the same ids (ADR-0264).
///
/// ```
/// use crumbkit_client::SchemaId;
///
/// const BOOKS_LIST: SchemaId = SchemaId::new("shelf", "books-list", 1);
///
/// assert_eq!(BOOKS_LIST.to_string(), "shelf/books-list/v1");
/// assert_eq!(BOOKS_LIST.tool().failure_id(), "shelf/failure/v1");
/// ```
///
/// A constant with an id that breaks a rule fails to compile:
///
/// ```compile_fail
/// const BAD: crumbkit_client::SchemaId = crumbkit_client::SchemaId::new("Shelf", "books-list", 1);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SchemaId {
    /// The component that owns the document, such as `shelf`.
    component: &'static str,
    /// The document's name within its component, such as `books-list`.
    name: &'static str,
    /// The version, from 1.
    version: u32,
}

impl SchemaId {
    /// Returns the id `component/name/vN`.
    ///
    /// # Panics
    ///
    /// Panics unless `component` is labels joined by single dots, each
    /// label non-empty lowercase ASCII letters, digits, underscores and
    /// dashes, `name` is non-empty lowercase ASCII letters, digits and
    /// dashes, and `version` is at least 1. In a `const` the panic is a
    /// compile error.
    #[must_use]
    pub const fn new(component: &'static str, name: &'static str, version: u32) -> Self {
        assert!(
            is_component(component),
            "a document component is labels joined by single dots, each non-empty lowercase ASCII letters, digits, underscores and dashes"
        );
        assert!(
            is_name(name),
            "a document name is non-empty lowercase ASCII letters, digits and dashes"
        );
        assert!(version >= 1, "a document version is at least 1");
        Self {
            component,
            name,
            version,
        }
    }

    /// Returns the tool that prints the document, named by the document's
    /// component.
    #[must_use]
    pub const fn tool(self) -> ToolId {
        ToolId(self.component)
    }

    /// Returns the component, such as `shelf`.
    #[must_use]
    pub const fn component(self) -> &'static str {
        self.component
    }

    /// Returns the name, such as `books-list`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        self.name
    }

    /// Returns the version, from 1.
    #[must_use]
    pub const fn version(self) -> u32 {
        self.version
    }

    /// Reports whether `id` is exactly this id. `shelf/books-list/v2` is not
    /// `shelf/books-list/v1`.
    #[must_use]
    pub fn is(self, id: &str) -> bool {
        let Some(rest) = id.strip_prefix(self.component) else {
            return false;
        };
        let Some(rest) = rest.strip_prefix('/') else {
            return false;
        };
        let Some(rest) = rest.strip_prefix(self.name) else {
            return false;
        };
        rest.strip_prefix("/v")
            .is_some_and(|version| version == self.version.to_string())
    }
}

impl fmt::Display for SchemaId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}/v{}", self.component, self.name, self.version)
    }
}

/// The tool that prints a document, named by its document component, such
/// as `board`. crumbkit names a tool's failure document
/// `<component>/failure/v1`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ToolId(&'static str);

impl ToolId {
    /// Returns the tool whose documents have the component `component`.
    ///
    /// # Panics
    ///
    /// Panics unless `component` follows the rule of [`SchemaId::new`]. In
    /// a `const` the panic is a compile error.
    #[must_use]
    pub const fn new(component: &'static str) -> Self {
        assert!(
            is_component(component),
            "a document component is labels joined by single dots, each non-empty lowercase ASCII letters, digits, underscores and dashes"
        );
        Self(component)
    }

    /// Returns the component, such as `board`.
    #[must_use]
    pub const fn component(self) -> &'static str {
        self.0
    }

    /// Returns the id of the tool's failure document, `<component>/failure/v1`.
    #[must_use]
    pub fn failure_id(self) -> String {
        format!("{}/failure/v1", self.0)
    }
}

/// Returns whether `text` is a component: labels joined by single dots,
/// each a non-empty run of lowercase ASCII letters, digits, `_` and `-`.
/// crumbkit's `segment::is_component` holds the same rule.
const fn is_component(text: &str) -> bool {
    let bytes = text.as_bytes();
    if bytes.is_empty() {
        return false;
    }
    // A `const fn` cannot call iterator methods, so this loop walks the
    // bytes by index. `label` counts the bytes of the current label.
    let mut index = 0;
    let mut label = 0;
    while index < bytes.len() {
        let byte = bytes[index];
        if byte == b'.' {
            if label == 0 {
                return false;
            }
            label = 0;
        } else if byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_' || byte == b'-'
        {
            label += 1;
        } else {
            return false;
        }
        index += 1;
    }
    label > 0
}

/// Returns whether `text` is a document name: a non-empty run of lowercase
/// ASCII letters, digits and `-`. crumbkit's `segment::is_segment` with `-`
/// holds the same rule.
const fn is_name(text: &str) -> bool {
    let bytes = text.as_bytes();
    if bytes.is_empty() {
        return false;
    }
    let mut index = 0;
    while index < bytes.len() {
        let byte = bytes[index];
        if !(byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-') {
            return false;
        }
        index += 1;
    }
    true
}
