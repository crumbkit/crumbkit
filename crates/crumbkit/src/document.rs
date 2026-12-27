//! The typed id of a JSON document.

use std::fmt;
use std::marker::PhantomData;

use crate::{AsFailure, Batch, Headed, Listing, Row};
use crumbkit_codes::{is_component, is_segment};

mod envelope;
#[cfg(test)]
mod tests;

pub use envelope::Envelope;

/// The id of a JSON document whose `data` holds a `T`, such as
/// `shelf/books-list/v1`, with a one-line description of the document.
///
/// A tool declares one constant for each result it prints, and passes it to
/// `crumbkit::finish` with the result. The type parameter ties the id to
/// the result type, so the compiler rejects a document paired with the wrong
/// result.
///
/// The component names the document's owner, such as `shelf`, and may be
/// a domain such as `example.dev`. The name of a document that a command
/// prints is the command's path below the tool's name, with its words
/// joined by `-`, so `shelf books list`
/// prints `shelf/books-list/v1` and an agent can tell the id from the
/// command and the command from the id (ADR-0007). A cargo subcommand's
/// path starts below `cargo <name>`, so `cargo crumbkit weigh` prints
/// `crumbkit/weigh/v1`. A document that no command prints on its own, such
/// as `<tool>/failure/v1`, names what it holds. crumbkit-test's
/// `check_document_ids` checks the rule for every leaf of a tool record,
/// and a tool can opt out of it for a command with a stated reason.
///
/// The description is what `schemas list` shows for the document and the
/// `description` of its JSON Schema.
///
/// A document has crumbkit's envelope unless the tool chooses another with
/// [`Document::envelope`]. A command can print an existing document
/// unchanged without an envelope while the tool migrates (ADR-0036).
///
/// ```
/// # #[derive(serde::Serialize, schemars::JsonSchema)]
/// # struct Book { id: u32 }
/// # impl crumbkit::Row for Book { const COLUMNS: &'static [&'static str] = &["id"]; }
/// use crumbkit::Document;
///
/// const BOOKS_LIST: Document<Vec<Book>> =
///     Document::new("shelf", "books-list", 1, "The books in the catalogue.");
///
/// assert_eq!(BOOKS_LIST.to_string(), "shelf/books-list/v1");
/// ```
pub struct Document<T> {
    /// The component that owns the document, such as `shelf` or
    /// `example.dev`.
    component: &'static str,
    /// The document's name within its component, such as `books-list`.
    name: &'static str,
    /// The version, which starts at 1.
    version: u32,
    /// One line that says what the document holds, such as `One page of the
    /// catalogue and the number of books in it.`
    description: &'static str,
    /// The envelope that `crumbkit::finish` prints the result in with
    /// `--json`, which the tool chose with `envelope`.
    envelope: Envelope,
    /// Whether the first answer prints even when it alone passes the output
    /// budget.
    first_always: bool,
    /// The wording of the note that a listing or a stream with no rows
    /// prints, or `None` for crumbkit's default wording.
    empty: Option<&'static str>,
    /// Whether a batch prints each row's bytes in text under a `head`-style
    /// header, which the tool chose with `headed`.
    headed: bool,
    /// The function that returns the bytes of the row at a position of a
    /// headed batch, which `headed` sets. An untyped document has none.
    bytes_of: Option<RowBytes<T>>,
    /// What the text of a listing does beyond its columns, which the tool
    /// chose with `only_problems` and `long_noted`.
    listing: ListingText,
    /// Whether crumbkit or one of its add-on crates owns the document, which
    /// [`Document::built_in`] sets.
    built_in: bool,
    /// `PhantomData<fn() -> T>` ties the document to `T` without holding a
    /// `T`. A function pointer is `Send` and `Sync` whatever it returns, so
    /// `Document<T>` is `Send` and `Sync` for every `T`; `PhantomData<T>`
    /// would make it so only when `T` is. The `Clone` and `Copy` impls below
    /// are written by hand because `#[derive]` would require `T: Copy`, so
    /// `Document<T>` is `Copy` for every `T` as well.
    result: PhantomData<fn() -> T>,
}

impl<T> Document<T> {
    /// Returns the document `component/name/vN`, which `description`
    /// describes in one line.
    ///
    /// # Panics
    ///
    /// Panics unless `component` is labels joined by single dots, such as
    /// `shelf` or `example.dev`, each label non-empty lowercase ASCII
    /// letters, digits, underscores and dashes, `name` is non-empty lowercase ASCII letters, digits
    /// and dashes, `version` is at least 1, and `description` is non-empty
    /// and holds no line break. A `const` that calls it with such arguments
    /// fails to compile:
    ///
    /// ```compile_fail
    /// const BAD: crumbkit::Document<()> =
    ///     crumbkit::Document::new("Shelf", "books-list", 1, "The books.");
    /// ```
    #[must_use]
    pub const fn new(
        component: &'static str,
        name: &'static str,
        version: u32,
        description: &'static str,
    ) -> Self {
        assert!(
            is_component(component),
            "a document component is labels joined by single dots, each non-empty lowercase ASCII letters, digits, underscores and dashes"
        );
        assert!(
            is_segment(name, b'-'),
            "a document name is non-empty lowercase ASCII letters, digits and dashes"
        );
        assert!(version >= 1, "a document version is at least 1");
        assert!(
            is_one_line(description),
            "a document description is one non-empty line"
        );
        Self {
            component,
            name,
            version,
            description,
            envelope: Envelope::Crumbkit,
            first_always: false,
            empty: None,
            headed: false,
            bytes_of: None,
            listing: ListingText {
                only_problems: false,
                long_note: false,
            },
            built_in: false,
            result: PhantomData,
        }
    }

    /// Returns the same document marked as one that crumbkit or one of its
    /// add-on crates provides, such as `commands list`'s or `self usage`'s.
    /// `commands list` marks the row of a command whose leaf declares such
    /// a document with `built_in`, so a program that reads the tree tells
    /// crumbkit's commands from the tool's own without comparing names.
    ///
    /// It is hidden because only crumbkit's crates call it, where they
    /// define their documents. A tool never marks its own documents
    /// (ADR-0198).
    #[doc(hidden)]
    #[must_use]
    pub const fn built_in(mut self) -> Self {
        self.built_in = true;
        self
    }

    /// Reports whether [`Document::built_in`] marked the document. It is
    /// hidden because only crumbkit's `commands list` and the tests of
    /// crumbkit's own crates read it.
    #[doc(hidden)]
    #[must_use]
    pub const fn is_built_in(&self) -> bool {
        self.built_in
    }

    /// Returns the same document with its first answer always printed: a
    /// single row or a prose result prints whole even when it passes the
    /// tool's output budget, a listing or a list prints at least its first
    /// row, and a batch prints its first answer. Without it,
    /// `crumbkit::finish` refuses a single result that passes the budget
    /// (ADR-0046), and refuses a batch's first answer that passes the
    /// budget alone with that answer's own failure, in text and with
    /// `--json` (ADR-0084).
    #[must_use]
    pub const fn always_print_first(mut self) -> Self {
        self.first_always = true;
        self
    }

    /// Reports whether [`Document::always_print_first`] was called. It is
    /// hidden because only crumbkit and crumbkit-test read it.
    #[doc(hidden)]
    #[must_use]
    pub const fn get_always_print_first(&self) -> bool {
        self.first_always
    }

    /// Returns the same document with `text` as the wording of the note that
    /// a listing with no matching rows, or a stream that ends with no rows,
    /// prints after its header, such as `note: the shelf holds no books`.
    /// crumbkit adds the `note: ` prefix. Without it, the note reads `no
    /// {description} match`, with the listing's description, such as `no
    /// books match` (ADR-0050).
    ///
    /// # Panics
    ///
    /// Panics unless `text` is non-empty and holds no line break. A `const`
    /// that calls it with such a text fails to compile.
    #[must_use]
    pub const fn when_empty(mut self, text: &'static str) -> Self {
        assert!(is_one_line(text), "an empty note is one non-empty line");
        self.empty = Some(text);
        self
    }

    /// Returns the wording that [`Document::when_empty`] set, or `None` when
    /// the document uses crumbkit's default wording.
    #[must_use]
    pub(crate) const fn empty_note(&self) -> Option<&'static str> {
        self.empty
    }

    /// Returns the component that owns the document, such as `shelf`.
    #[must_use]
    pub const fn component(&self) -> &'static str {
        self.component
    }

    /// Returns the document with `component` in place of its own, which
    /// [`ToolName`](crate::ToolName) checked is a document component.
    pub(crate) const fn with_component(self, component: &'static str) -> Self {
        Self { component, ..self }
    }

    /// Returns the document's name within its component, such as
    /// `books-list`.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        self.name
    }

    /// Returns the document's version, such as 1.
    #[must_use]
    pub const fn version(&self) -> u32 {
        self.version
    }

    /// Returns the one-line description of the document.
    #[must_use]
    pub const fn description(&self) -> &'static str {
        self.description
    }

    /// Reports whether [`Document::headed`] was called, so a batch prints
    /// each row's bytes in text under a `head`-style header. It is hidden
    /// because only crumbkit and crumbkit-test read it.
    #[doc(hidden)]
    #[must_use]
    pub const fn is_headed(&self) -> bool {
        self.headed
    }

    /// Returns the function that [`Document::headed`] set, which returns
    /// the bytes of the row at a position among a batch's rows, or `None`
    /// for that row's place when the row holds no bytes or the position is
    /// past the last row. It is `None` for a document that is not headed,
    /// and for every untyped document. `crumbkit::finish` calls it to print
    /// a headed batch.
    #[must_use]
    pub(crate) const fn headed_bytes(&self) -> Option<RowBytes<T>> {
        self.bytes_of
    }

    /// Reports whether [`Document::only_problems`] was called, so the
    /// default text of the listing lists only the rows that report a
    /// problem.
    #[must_use]
    pub(crate) const fn lists_only_problems(&self) -> bool {
        self.listing.only_problems
    }

    /// Reports whether [`Document::long_noted`] was called, so the
    /// listing's text prints a note under `--long`.
    #[must_use]
    pub(crate) const fn has_long_note(&self) -> bool {
        self.listing.long_note
    }

    /// Returns what the text of a listing does beyond its columns, which
    /// decides whether the command offers `--long` without long columns.
    pub(crate) const fn listing_text(&self) -> ListingText {
        self.listing
    }

    /// Returns the same id, description, choice of envelope, budget
    /// settings, empty note, text form, choice of rows, long note and
    /// built-in mark as a `Document<()>`, which no
    /// longer names the result type, so one list can hold the documents of
    /// results of different types. crumbkit's
    /// help leaves keep their documents in this form.
    #[must_use]
    pub const fn untyped(self) -> Document<()> {
        Document {
            component: self.component,
            name: self.name,
            version: self.version,
            description: self.description,
            envelope: self.envelope,
            first_always: self.first_always,
            empty: self.empty,
            headed: self.headed,
            bytes_of: None,
            listing: self.listing,
            built_in: self.built_in,
            result: PhantomData,
        }
    }
}

impl<R: Headed, E: AsFailure> Document<Batch<R, E>> {
    /// Returns the same batch document with each row's bytes printed in text
    /// the way `head` prints several files, in place of a table.
    ///
    /// When the caller gave more than one key, `crumbkit::finish` prints a
    /// line `==> KEY <==` before each row that prints, with a blank line
    /// before every such line but the first, and then the row's bytes
    /// unchanged with no line feed added. With one key it prints the bytes
    /// alone. A row whose [`Headed::bytes`] returns `None` prints as one
    /// line of compact JSON with every field. A key whose lookup failed gets
    /// no header, and its failure prints on standard error.
    ///
    /// Each row prints whole or not at all. The first row prints past the
    /// output budget when the document is marked with
    /// [`Document::always_print_first`]. Otherwise a first row that passes
    /// the budget alone is refused with its own failure, as the first row
    /// of every batch is, and every later row and every unfetched key are
    /// left out. From the first later row that does not fit, that row,
    /// every later row and every unfetched key are left out. One
    /// over-budget failure names the keys left out.
    ///
    /// With `--json` the batch prints as its ordinary document, with every
    /// field of each row unless `--fields` names some. The leaf offers
    /// neither `--long` nor `--full`, and `parse` refuses `--fields` and
    /// `--long` without `--json`, because the text has no columns
    /// (ADR-0062). `--long` or `--full` with `--json` prints what `--json`
    /// alone prints, with a note that the flag adds nothing (ADR-0149).
    #[must_use]
    pub const fn headed(mut self) -> Self {
        self.headed = true;
        self.bytes_of = Some(row_bytes::<R, E>);
        self
    }
}

impl<R: Row, S> Document<Listing<R, S>> {
    /// Returns the same listing document with a default text that lists
    /// only the rows that report a problem, as [`Row::PROBLEM`] decides,
    /// such as the failed checks of a check command (ADR-0138).
    ///
    /// Without `--json`, `--long` or `--fields`, `crumbkit::finish` prints
    /// the summary lines, and then the table of the rows that report a
    /// problem, each with its child lines. When no row reports one, the text
    /// is the summary lines alone, with no header. The count line, the
    /// empty note of a listing without rows, the note that counts the rows
    /// that report a problem and the exit do not change. `--long` and
    /// `--fields` print every row, up to the 20 rows of text of a command
    /// with `--limit` and `--all`, and `--json` holds every row unchanged. The option is the strictest
    /// case of [`Row::in_default_text`]: the default text leaves out each
    /// row that reports no problem, whatever that method returns
    /// (ADR-0157).
    ///
    /// The leaf offers `--long` even when the row type has no long columns,
    /// because `--long` lists every row, and its help prints a `Rows:` line
    /// that names each view that lists every row. A row type that sets
    /// [`Row::WHOLE`] and names no columns offers no `--long`, so its text
    /// lists every row only through `--json`.
    ///
    /// ```
    /// # #[derive(serde::Serialize, schemars::JsonSchema)]
    /// # struct Check { package: String, passed: bool }
    /// # impl crumbkit::Row for Check {
    /// #     const COLUMNS: &'static [&'static str] = &["package", "passed"];
    /// #     const PROBLEM: Option<crumbkit::Problem<Self>> =
    /// #         Some(crumbkit::Problem::by("passed", |check| !check.passed));
    /// # }
    /// use crumbkit::{Document, Listing};
    ///
    /// const CHECKS: Document<Listing<Check>> =
    ///     Document::new("lint", "checks", 1, "The checks of each package.").only_problems();
    /// ```
    #[must_use]
    pub const fn only_problems(mut self) -> Self {
        self.listing.only_problems = true;
        self
    }

    /// Returns the same listing document, declaring that its listing
    /// carries a long note, which [`Listing::long_note`] sets and the text
    /// prints on standard error under `--long` only (ADR-0139).
    ///
    /// The leaf then offers `--long` even when the row type has no long
    /// columns, so `--long` prints the note, and its `-h` and `--help`
    /// print the line `Long note: --long prints a note on standard
    /// error.` A row type that has long columns offers `--long` without
    /// this declaration, and its long note prints all the same. A row type
    /// that sets [`Row::WHOLE`] and names no columns offers no `--long`, as
    /// for [`Document::only_problems`].
    ///
    /// ```
    /// # #[derive(serde::Serialize, schemars::JsonSchema)]
    /// # struct Usage { path: String, bytes: u64 }
    /// # impl crumbkit::Row for Usage {
    /// #     const COLUMNS: &'static [&'static str] = &["path", "bytes"];
    /// # }
    /// use crumbkit::{Document, Listing};
    ///
    /// const USAGE: Document<Listing<Usage>> =
    ///     Document::new("du", "usage", 1, "The space of each directory.").long_noted();
    ///
    /// let usage = Listing::from_all(Vec::<Usage>::new(), None)
    ///     .long_note("Sizes are blocks on disk, and a hard-linked file counts once.");
    /// ```
    #[must_use]
    pub const fn long_noted(mut self) -> Self {
        self.listing.long_note = true;
        self
    }
}

/// What the text of a listing does beyond its columns. Each setting makes
/// the command offer `--long` although the row type has no long columns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ListingText {
    /// Whether the default text lists only the rows that report a problem,
    /// so `--long` lists every row (ADR-0138).
    pub(crate) only_problems: bool,
    /// Whether the text prints a long note under `--long` (ADR-0139).
    pub(crate) long_note: bool,
}

impl ListingText {
    /// Reports whether `--long` changes the text although the row type has
    /// no long columns.
    pub(crate) const fn changed_by_long(self) -> bool {
        self.only_problems || self.long_note
    }
}

/// A function that returns the bytes of the row at a position among the
/// rows of a result, or `None` when that row holds none.
type RowBytes<T> = fn(&T, usize) -> Option<&[u8]>;

/// Returns the bytes of the row at `index` among the rows of `batch`, or
/// `None` when that row holds none or `index` is past the last row.
fn row_bytes<R: Headed, E: AsFailure>(batch: &Batch<R, E>, index: usize) -> Option<&[u8]> {
    let row = batch.rows().get(index)?;
    row.bytes().map(crate::Bytes::as_slice)
}

/// Returns whether `text` is non-empty and holds no `\n` or `\r`.
pub(crate) const fn is_one_line(text: &str) -> bool {
    let bytes = text.as_bytes();
    if bytes.is_empty() {
        return false;
    }
    // A `const fn` cannot call iterator methods, so this loop walks the bytes
    // by index.
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'\n' || bytes[index] == b'\r' {
            return false;
        }
        index += 1;
    }
    true
}

/// Lets [`ToolName::document`](crate::ToolName::document) put the tool's
/// component in place of `crumbkit`.
impl<T> crumbkit_codes::Renamed for Document<T> {
    fn component(&self) -> &str {
        Document::component(self)
    }

    fn with_component(self, component: &'static str) -> Self {
        Document::with_component(self, component)
    }
}

impl<T> Clone for Document<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Document<T> {}

/// Prints the id, such as `shelf/books-list/v1`.
impl<T> fmt::Display for Document<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}/v{}", self.component, self.name, self.version)
    }
}

/// Prints the id inside `Document(...)`, such as `Document(shelf/books-list/v1)`.
impl<T> fmt::Debug for Document<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Document({self})")
    }
}
