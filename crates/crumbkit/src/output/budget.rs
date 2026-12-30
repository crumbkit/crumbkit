//! The output budget: the most bytes that a run prints on standard output,
//! the variable that lowers it, the writer that measures a result before it
//! prints, and the failure of a result that does not fit (ADR-0046).

use std::ffi::OsStr;
use std::fmt;
use std::io::{self, Write};

use serde::Serialize;
use serde::ser::{SerializeMap, Serializer};

use crate::printable::Printable;
use crate::{Call, Code, Failure, Field, FieldValue, Recovery, ToolName};

#[cfg(test)]
mod tests;

/// The output budget of a tool that sets none: 1 MiB.
pub(crate) const DEFAULT: usize = 1_048_576;

/// The end of the name of the environment variable that lowers the budget
/// of one run, which crumbkit-test's `check_output_budget` sets. The name
/// starts with the tool's name, such as `SHELF_OUTPUT_BUDGET` (ADR-0079).
pub(crate) const VARIABLE: &str = "OUTPUT_BUDGET";

/// Returns the budget of a run of `tool`, whose budget is `budget`, after
/// the value of the tool's [`VARIABLE`], which lowers it and never raises
/// it.
pub(crate) fn from_environment(budget: usize, tool: ToolName) -> usize {
    #[expect(
        clippy::disallowed_methods,
        reason = "the output budget owns the variable that lowers it"
    )]
    let value = std::env::var_os(tool.variable(VARIABLE));
    lowered(budget, value.as_deref())
}

/// Returns `budget` lowered to `value` when `value` is a whole number of
/// bytes from 1 up to `budget`. Any other value, such as a larger number, 0
/// or text, leaves `budget` unchanged, so a run can never print more than
/// the tool allows.
pub(crate) fn lowered(budget: usize, value: Option<&OsStr>) -> usize {
    let Some(bytes) = value
        .and_then(OsStr::to_str)
        .and_then(|text| text.parse::<usize>().ok())
    else {
        return budget;
    };
    if bytes == 0 {
        budget
    } else {
        bytes.min(budget)
    }
}

/// A writer that keeps nothing and counts the bytes it receives, so `finish`
/// learns the size of a result with fewer rows without allocating.
#[derive(Debug, Default)]
pub(super) struct Counter {
    /// The bytes received so far.
    pub(super) bytes: usize,
}

impl Write for Counter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.bytes = self.bytes.saturating_add(buf.len());
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Returns the number of bytes that `write` writes.
pub(super) fn measure(write: impl FnOnce(&mut Counter) -> io::Result<()>) -> io::Result<usize> {
    let mut counter = Counter::default();
    write(&mut counter)?;
    Ok(counter.bytes)
}

/// The room that a [`Buffer`] starts with when the budget is larger: 16 KiB,
/// which holds most results, so most results allocate one buffer.
const START: usize = 16_384;

/// A writer that keeps the bytes it receives up to a budget, so `finish`
/// serializes a result that fits once and then prints it. A write that
/// would pass the budget fails, which stops the serialization.
#[derive(Debug)]
pub(super) struct Buffer {
    /// The bytes received so far.
    bytes: Vec<u8>,
    /// The most bytes that the buffer keeps.
    budget: usize,
    /// Whether a write would have passed the budget.
    over: bool,
}

impl Write for Buffer {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if buf.len() > self.budget - self.bytes.len() {
            self.over = true;
            return Err(io::Error::other("the result passes the output budget"));
        }
        self.bytes.extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Returns the bytes that `write` writes, or `None` when they pass
/// `budget`. The buffer never holds more than `budget` bytes.
pub(super) fn buffered(
    budget: usize,
    write: impl FnOnce(&mut Buffer) -> io::Result<()>,
) -> io::Result<Option<Vec<u8>>> {
    let mut buffer = Buffer {
        bytes: Vec::with_capacity(budget.min(START)),
        budget,
        over: false,
    };
    let written = write(&mut buffer);
    if buffer.over {
        return Ok(None);
    }
    written?;
    Ok(Some(buffer.bytes))
}

/// Returns the largest count from `low` to `high` for which `fits` is true,
/// or `low` when none is.
///
/// The binary search relies on a result with more rows never being shorter.
/// A text table breaks that when its first rows fill no column: it prints
/// every header until a row fills a column, and that row then drops the
/// headers of the others (ADR-0314). The search can then return a smaller
/// count than the largest that fits. A count above `low` that it returns
/// always fits, so the result never passes the budget.
pub(super) fn largest(
    low: usize,
    high: usize,
    mut fits: impl FnMut(usize) -> io::Result<bool>,
) -> io::Result<usize> {
    let mut found = low;
    let (mut from, mut to) = (low, high);
    while from <= to {
        let middle = from + (to - from) / 2;
        if fits(middle)? {
            found = middle;
            from = middle + 1;
        } else if middle == 0 {
            break;
        } else {
            to = middle - 1;
        }
    }
    Ok(found)
}

/// The mark of a listing or a list that the budget cut short, which its
/// JSON document holds under `cut`: the over-budget code and the bytes that
/// the result had.
#[derive(Debug)]
pub(super) struct Cut {
    /// The over-budget code as the run printed it.
    pub(super) code: String,
    /// The bytes that the result had to fit in.
    pub(super) budget: usize,
    /// Whether the result is a listing whose command has `--limit`, so the
    /// cut line names it. The JSON document leaves it out.
    pub(super) pages: bool,
}

/// Reports whether the command that `words`, the words after the program
/// name, name in `command` has a visible `--limit`, as a command that
/// flattens [`Page`](crate::Page) has. Words that name no subcommand name
/// the root.
pub(super) fn pages<T: AsRef<OsStr>>(command: &clap::Command, words: &[T]) -> bool {
    crate::command_path(command, words)
        .iter()
        .try_fold(command, |node, name| node.find_subcommand(name))
        .is_some_and(|leaf| {
            leaf.get_arguments()
                .any(|arg| arg.get_long() == Some("limit") && !arg.is_hide_set())
        })
}

impl Serialize for Cut {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(2))?;
        map.serialize_entry("code", &self.code)?;
        map.serialize_entry("budget", &self.budget)?;
        map.end()
    }
}

/// Writes the line that ends the text of a result that the budget cut
/// short, such as `Showing 812 of 5000 books, because output stops at
/// 1048576 bytes. Ask for less with --limit or --fields.` A listing without
/// a `total` gives no count, as in `Showing 812 books, because ...`, and
/// names one shown row with `singular`, as in `Showing 1 book, because
/// ...`. The line names `--limit` only when `pages` says the result is a
/// listing whose command has it, and names only `--fields` otherwise, as
/// for a list, which has no paging flags.
pub(super) fn write_cut_line(
    out: &mut Printable,
    shown: usize,
    total: Option<usize>,
    description: Option<&str>,
    singular: Option<&str>,
    budget: usize,
    pages: bool,
) {
    let start = super::listing::shown_start(shown, total, description, singular);
    let flags = if pages {
        "--limit or --fields"
    } else {
        "--fields"
    };
    out.line(format_args!(
        "{start}, because output stops at {}. Ask for less with {flags}.",
        byte_count(budget)
    ));
}

/// Returns `bytes` as a count of bytes, such as `1 byte` or `400 bytes`,
/// as the cut line and the over-budget failure name the budget.
pub(super) fn byte_count(bytes: usize) -> String {
    if bytes == 1 {
        "1 byte".to_owned()
    } else {
        format!("{bytes} bytes")
    }
}

/// The kind of result that passed the budget, which decides the failure's
/// message, fields and recovery.
#[derive(Clone, Debug)]
pub(super) enum Over {
    /// A batch whose later answers were left out.
    Batch {
        /// The keys of the answers left out that the failure names, in the
        /// order the caller gave them.
        left_out: Vec<String>,
        /// The index of the first answer left out among the answers in the
        /// order the batch was given them, counted from 0. Every later
        /// answer that is not one of the batch's failures was left out too.
        from: Option<usize>,
        /// The number of answers left out that the failure does not name:
        /// those without a key, and those whose keys did not fit.
        unlisted: usize,
        /// The call that fetches every key left out in one run.
        fetch: Option<Call>,
    },
    /// A single row or a list of rows that crumbkit refused whole.
    Row,
    /// A prose or bytes result, which no flag makes smaller.
    Whole,
    /// A stream that stopped before the line that would pass the budget.
    Stream,
}

/// The failure of a result that passed the output budget.
#[derive(Debug)]
pub(super) struct OverBudget {
    /// The over-budget code: the document's own, or crumbkit's.
    pub(super) code: Code<'static>,
    /// The bytes that the result had to fit in.
    pub(super) budget: usize,
    /// What passed the budget.
    pub(super) over: Over,
}

impl fmt::Display for OverBudget {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let budget = byte_count(self.budget);
        match &self.over {
            Over::Batch {
                left_out, unlisted, ..
            } => {
                match left_out.len().saturating_add(*unlisted) {
                    1 => write!(
                        f,
                        "1 more answer did not fit in the output budget of {budget}"
                    )?,
                    count => write!(
                        f,
                        "{count} more answers did not fit in the output budget of {budget}"
                    )?,
                }
                if *unlisted > 0 && !left_out.is_empty() {
                    write!(
                        f,
                        ". The recovery covers the keys listed in left_out, and a later run covers the other {unlisted}"
                    )?;
                }
                Ok(())
            }
            Over::Row | Over::Whole => {
                write!(f, "the result is larger than the output budget of {budget}")
            }
            Over::Stream => write!(f, "the stream stopped at the output budget of {budget}"),
        }
    }
}

impl std::error::Error for OverBudget {}

impl Failure for OverBudget {
    fn code(&self) -> Code<'_> {
        self.code
    }

    fn recovery(&self) -> Recovery {
        match &self.over {
            Over::Batch {
                left_out,
                fetch: Some(call),
                ..
            } if !left_out.is_empty() => Recovery::Run(call.clone()),
            Over::Batch { .. } => Recovery::Hint(
                "run the command again with the keys that were not answered".to_owned(),
            ),
            Over::Row => Recovery::Hint("ask for fewer fields with --fields".to_owned()),
            Over::Whole => Recovery::None {
                reason: "no flag makes this answer smaller".to_owned(),
            },
            Over::Stream => {
                Recovery::Hint("ask for fewer rows, or for fewer fields with --fields".to_owned())
            }
        }
    }

    fn fields(&self) -> Vec<Field<'_>> {
        let budget = Field::new("budget", self.budget);
        match &self.over {
            Over::Batch {
                left_out,
                from,
                unlisted,
                ..
            } => {
                let mut fields = vec![Field::new("left_out", FieldValue::list(left_out))];
                if let Some(from) = from {
                    fields.push(Field::new("left_out_from", *from));
                }
                if *unlisted > 0 {
                    fields.push(Field::new("unlisted", *unlisted));
                }
                fields.push(budget);
                fields
            }
            Over::Row | Over::Whole | Over::Stream => vec![budget],
        }
    }
}
