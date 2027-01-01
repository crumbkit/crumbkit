//! The result of a command that takes many ids.

use std::fmt;

use serde::{Serialize, Serializer};

use crate::{AsFailure, Failure, Lines, Row, Shape};

#[cfg(test)]
mod tests;

/// The result of a command that takes many keys, such as ids: one result
/// for each key, in the order the caller gave the keys, where a result is a
/// row or a failure.
///
/// [`Batch::new`] takes the keys. The handler then pushes one `Result` per
/// key, in the order of the keys, with [`Batch::push`] or `extend`.
///
/// `crumbkit::finish` prints the rows as a `Vec` of rows prints, and then
/// each failure on standard error as it prints a failed command, with a
/// `key:` line that names the key it failed on and the key's index. A batch
/// with no rows prints nothing on standard output in text. With `--json`,
/// the document holds the rows under `data` and the failures under
/// `failures`, each with its `key` and `index`. A batch with at least one
/// failure exits with code 1.
///
/// ```
/// # use std::fmt;
/// # use crumbkit::{Call, Code, Failure, Recovery};
/// # #[derive(serde::Serialize, schemars::JsonSchema)]
/// # struct Book { id: u32 }
/// # impl crumbkit::Row for Book { const COLUMNS: &'static [&'static str] = &["id"]; }
/// # const NOT_FOUND: Code<'static> = Code::from_spelling("shelf::books::not_found");
/// # #[derive(Debug)]
/// # struct NoSuchBook(u32);
/// # impl fmt::Display for NoSuchBook {
/// #     fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
/// #         write!(f, "the catalogue has no book {}", self.0)
/// #     }
/// # }
/// # impl std::error::Error for NoSuchBook {}
/// # impl Failure for NoSuchBook {
/// #     fn code(&self) -> Code<'_> { NOT_FOUND }
/// #     fn recovery(&self) -> Recovery { Recovery::Run(Call::new(&["books", "list"])) }
/// # }
/// # fn find(id: u32) -> Result<Book, NoSuchBook> {
/// #     if id == 2 { Ok(Book { id }) } else { Err(NoSuchBook(id)) }
/// # }
/// use crumbkit::Batch;
///
/// fn show(ids: &[u32]) -> Batch<Book, NoSuchBook> {
///     let mut batch = Batch::new(ids);
///     batch.extend(ids.iter().map(|&id| find(id)));
///     batch
/// }
/// # let _ = show(&[2, 7, 9]);
/// ```
#[derive(Debug)]
pub struct Batch<R: Row, E: AsFailure> {
    /// The keys as text, in the order the caller gave them.
    keys: Vec<String>,
    /// The rows, in the order of their keys.
    rows: Vec<R>,
    /// The failures, in the order of their keys.
    failures: Vec<E>,
    /// For each failure, the position of its result among the pushed
    /// results, which is the position of its key in `keys`.
    failure_positions: Vec<usize>,
    /// The line that the text output prints on standard error after the
    /// rows and before the failures.
    note: Option<Lines>,
}

impl<R: Row, E: AsFailure> Batch<R, E> {
    /// Returns an empty batch for `keys`. Each key is kept as text so any
    /// failure carries its key and index.
    #[must_use]
    pub fn new<K: fmt::Display>(keys: &[K]) -> Self {
        Self {
            keys: keys.iter().map(ToString::to_string).collect(),
            rows: Vec::new(),
            failures: Vec::new(),
            failure_positions: Vec::new(),
            note: None,
        }
    }

    /// Sets the note: the lines that the text output prints on standard error
    /// after the rows and before the failures. The JSON document leaves it out.
    #[must_use]
    pub fn note(mut self, text: impl Into<Lines>) -> Self {
        self.note = Some(text.into());
        self
    }

    /// Adds the result of the next key: a row for a key that worked, or a
    /// failure for a key that did not.
    pub fn push(&mut self, result: Result<R, E>) {
        let position = self.pushed();
        match result {
            Ok(row) => self.rows.push(row),
            Err(failure) => {
                self.failures.push(failure);
                self.failure_positions.push(position);
            }
        }
    }

    /// Returns the rows pushed so far, in the order of their keys, without
    /// the failures.
    #[must_use]
    pub fn rows(&self) -> &[R] {
        &self.rows
    }

    /// Returns the failures pushed so far, in the order of their keys.
    #[must_use]
    pub fn failures(&self) -> &[E] {
        &self.failures
    }

    /// Returns the note that [`Batch::note`] set, or `None` when the tool
    /// set none.
    #[must_use]
    pub fn get_note(&self) -> Option<&str> {
        self.note.as_ref().and_then(Lines::printed)
    }

    /// Returns the number of results pushed so far, which is every row and
    /// every failure.
    fn pushed(&self) -> usize {
        self.rows.len() + self.failures.len()
    }
}

/// Adds each result in turn, as [`Batch::push`] does.
impl<R: Row, E: AsFailure> Extend<Result<R, E>> for Batch<R, E> {
    fn extend<T: IntoIterator<Item = Result<R, E>>>(&mut self, results: T) {
        for result in results {
            self.push(result);
        }
    }
}

/// Serializes the batch as the array of its rows.
/// `crumbkit::finish` writes the failures beside it, under `failures`.
impl<R: Row, E: AsFailure> Serialize for Batch<R, E> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.rows.serialize(serializer)
    }
}

impl<R: Row, E: AsFailure> crate::Rows for Batch<R, E> {
    fn rows(&self) -> &[R] {
        &self.rows
    }

    fn failures(&self) -> Option<Vec<&dyn Failure>> {
        Some(self.failures.iter().map(AsFailure::as_failure).collect())
    }
}

impl<R: Row, E: AsFailure> crate::row::Sealed for Batch<R, E> {
    type Row = R;
    const SHAPE: Shape = Shape::Batch;
    type Summary = crate::NoSummary;

    fn note(&self) -> Option<&Lines> {
        self.note.as_ref()
    }

    fn failure_indexes(&self) -> &[usize] {
        &self.failure_positions
    }

    fn key(&self, index: usize) -> Option<&str> {
        self.keys.get(index).map(String::as_str)
    }
}
