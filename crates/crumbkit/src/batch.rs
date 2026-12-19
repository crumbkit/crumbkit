//! The result of a command that takes many ids.

use std::fmt;

use serde::{Serialize, Serializer};

use crate::{AsFailure, Call, Failure, Lines, Row, Shape};

#[cfg(test)]
mod tests;

/// The result of a command that takes many keys, such as ids: one result
/// for each key, in the order the caller gave the keys, where a result is a
/// row or a failure.
///
/// [`Batch::new`] takes the command, the clap id of its argument that holds
/// the keys, and the keys. The handler then pushes one `Result` per key, in
/// the order of the keys, with [`Batch::push`] or `extend`. A tool whose
/// backend has a batch lookup, such as an SQL `IN` query, pushes the results
/// of that one call in key order. A tool that looks up one key per call
/// runs its lookups with `crumbkit::fetch_each` and extends the batch with
/// them.
///
/// A handler returns `Result<Batch<R, E>, E2>`. The outer `Err` is a failure
/// of the whole command, such as an unreachable server, and each failure
/// inside the batch belongs to one key.
///
/// The handler may stop before the last key, when `crumbkit::Room::has_room`
/// returns false. The keys after the last push were never fetched, and
/// `crumbkit::finish` ends the run with an over-budget failure that names
/// them in its `left_out` field beside the keys of any rows that did not
/// fit. A result pushed after the last key has no key.
///
/// `crumbkit::finish` prints the rows as a `Vec` of rows prints, and
/// then each failure on standard error as it prints a failed command, with
/// a `key:` line that names the key it failed on and the key's index. A
/// batch with no rows prints nothing on standard output in text. With
/// `--json`, the document holds the rows under `data` and the failures under
/// `failures`, each with its `key` and `index`. A batch with at least one
/// failure exits with code 1. [`Batch::note`] adds a line that the text
/// prints on standard error before the failures, as a listing's note
/// prints.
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
///     let mut batch = Batch::new(&["books", "show"], "ids", ids);
///     batch.extend(ids.iter().map(|&id| find(id)));
///     batch
/// }
/// # let _ = show(&[2, 7, 9]);
/// ```
#[derive(Debug)]
pub struct Batch<R: Row, E: AsFailure> {
    /// The command that takes the keys, by the names of its subcommands
    /// from the root.
    command: &'static [&'static str],
    /// The path from the clap root to the tool's help root that the
    /// command sits below, which a built-in batch of crumbkit sets with
    /// [`Batch::below`], or the empty path.
    root: &'static [&'static str],
    /// The clap id of the command's argument that holds the keys.
    arg: &'static str,
    /// The keys as text, in the order the caller gave them.
    keys: Vec<String>,
    /// The rows, in the order of their keys.
    rows: Vec<R>,
    /// For each row, the position of its result among the pushed results,
    /// which is the position of its key in `keys`.
    positions: Vec<usize>,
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
    /// Returns an empty batch of the command at `command`, the names of its
    /// subcommands from the root, whose argument with the clap id `arg`
    /// takes `keys`. Each key is kept as its text, which is how the
    /// over-budget failure names the keys it leaves out. The argument takes
    /// many values, because that failure's recovery passes it every key
    /// left out in one run.
    ///
    /// The function is not `const`, because it writes each key as text.
    #[must_use]
    pub fn new<K: fmt::Display>(
        command: &'static [&'static str],
        arg: &'static str,
        keys: &[K],
    ) -> Self {
        Self {
            command,
            root: &[],
            arg,
            keys: keys.iter().map(ToString::to_string).collect(),
            rows: Vec::new(),
            positions: Vec::new(),
            failures: Vec::new(),
            failure_positions: Vec::new(),
            note: None,
        }
    }

    /// Returns the batch with its command below `root`, the path from the
    /// clap root to the tool's help root, as [`Call::below`] does for the
    /// call that fetches the keys left out. `schemas show` uses it, because
    /// its command sits below the help root of a cargo subcommand.
    #[must_use]
    pub(crate) fn below(mut self, root: &'static [&'static str]) -> Self {
        self.root = root;
        self
    }

    /// Sets the note: the lines that the text output prints on standard error
    /// after the rows and before the failures, such as `Books 2 and 5 were
    /// removed from the shelf.` A string is one line, and a list from
    /// [`Lines::new`] prints one line for each item. The text carries its own
    /// full stop when it needs one. The note prints also when the output budget
    /// leaves out some of the rows. The JSON document leaves it out, as it
    /// leaves out a listing's note ([`Listing::note`](crate::Listing::note)).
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
            Ok(row) => {
                self.rows.push(row);
                self.positions.push(position);
            }
            Err(failure) => {
                self.failures.push(failure);
                self.failure_positions.push(position);
            }
        }
    }

    /// Returns the rows pushed so far, in the order of their keys, without
    /// the failures. A tool's test reads the rows of the batch that its
    /// handler returned here.
    #[must_use]
    pub fn rows(&self) -> &[R] {
        &self.rows
    }

    /// Returns the failures pushed so far, in the order of their keys. A
    /// tool's test reads the failures of the batch that its handler
    /// returned here.
    #[must_use]
    pub fn failures(&self) -> &[E] {
        &self.failures
    }

    /// Returns the note that [`Batch::note`] set, or `None` when the tool
    /// set none. The getter has the `get_` prefix because the builder
    /// takes the plain name, as `Tool` and `Leaf` getters do.
    #[must_use]
    pub fn get_note(&self) -> Option<&str> {
        self.note.as_ref().and_then(Lines::printed)
    }

    /// Returns the keys that the batch leaves out when it shows only its
    /// first `shown` rows, in the order the caller gave them: the keys of
    /// the rows after the first `shown`, then the keys the handler never
    /// fetched. A row whose result was pushed after the last key has no key
    /// and is `None`. A failed key is never left out. A tool's test reads
    /// here which keys a handler that stopped at the output budget left
    /// unfetched.
    #[must_use]
    pub fn left_out(&self, shown: usize) -> Vec<Option<&str>> {
        let cut = self.positions.get(shown..).unwrap_or_default();
        let unfetched = self.keys.get(self.pushed()..).unwrap_or_default();
        cut.iter()
            .map(|&position| self.keys.get(position).map(String::as_str))
            .chain(unfetched.iter().map(|key| Some(key.as_str())))
            .collect()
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
/// `crumbkit::finish` writes the failures beside it, under
/// `failures`.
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

    fn left_out(&self, shown: usize) -> Vec<Option<&str>> {
        Batch::left_out(self, shown)
    }

    fn note(&self) -> Option<&Lines> {
        self.note.as_ref()
    }

    fn failure_indexes(&self) -> &[usize] {
        &self.failure_positions
    }

    fn key(&self, index: usize) -> Option<&str> {
        self.keys.get(index).map(String::as_str)
    }

    fn row_indexes(&self) -> &[usize] {
        &self.positions
    }

    fn left_out_from(&self, shown: usize) -> Option<usize> {
        match self.positions.get(shown) {
            Some(&position) => Some(position),
            None => (self.pushed() < self.keys.len()).then_some(self.pushed()),
        }
    }

    fn fetch(&self) -> Option<Call> {
        Some(
            Call::new(self.command)
                .below(self.root)
                .all(self.arg, "left_out"),
        )
    }
}
