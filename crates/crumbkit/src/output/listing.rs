//! The lines that describe a listing in text: the summary lines, which print
//! on standard output above the table, and the lines that print on standard
//! error after the table, which are the count line of a listing whose text
//! leaves rows out, the note of a listing with no matching rows and the next
//! step.

use clap::Command;

use crate::printable::{Printable, escaped, is_escaped};
use crate::step::RenderedStep;
use crate::{Rows, Shape};

/// Returns whether `value` is a listing whose source holds rows that it
/// leaves out: fewer rows than its total, more rows that the tool did not
/// count, or rows beyond those the tool read from a capped source. Its JSON document then holds `"truncated": true`, as does a
/// document that the output budget cut short.
pub(super) fn leaves_out<T: Rows>(value: &T) -> bool {
    T::SHAPE == Shape::Listing && value.more()
}

/// Returns whether `value` is a listing with no matching rows: it holds no
/// rows, its source holds none that it leaves out, and it prints no text in
/// place of its rows.
pub(super) fn matches_none<T: Rows>(value: &T) -> bool {
    T::SHAPE == Shape::Listing
        && value.rows().is_empty()
        && !value.more()
        && value.in_place().is_none()
}

/// Returns the rows of `value` that a run that prints `text` may print:
/// none when its text prints in place of them, and otherwise every row.
pub(super) fn printed<T: Rows>(value: &T, text: bool) -> &[T::Row] {
    if text && value.in_place().is_some() {
        &[]
    } else {
        value.rows()
    }
}

/// Returns the text that `value` prints in place of its default text, when
/// the run prints text.
pub(super) fn in_place<T: Rows>(value: &T, text: bool) -> Option<String> {
    value
        .in_place()
        .filter(|_| text)
        .map(|place| place.text.clone())
}

/// Writes the count line, which ends the rows of a listing whose text
/// leaves rows out: `value` shows `shown` of its rows, and `every` is the
/// command line that prints every row (ADR-0050, ADR-0130).
///
/// A counted listing writes ``2 of 8 books; `shelf books list --all` prints
/// every one``, without the noun when it has no description. A listing
/// without a total writes ``2 books, and more match; `…` prints every
/// one``, which names one shown row with its singular, or `row` when it has
/// no description. A listing from a capped source writes ``20 of at least
/// 100 records; `…` prints 100 of them``, or `100 records, and more match`
/// when the text shows every row that the tool read. When `every` is
/// `None`, because the caller typed `--all`, the line stops before the
/// command. A listing that prints text in place of its rows writes that
/// text's own line. Otherwise it writes nothing.
pub(super) fn write_count_line<T: Rows>(
    out: &mut Printable,
    value: &T,
    shown: usize,
    every: Option<&str>,
) {
    if let Some(place) = value.in_place() {
        if let Some(end) = &place.end {
            out.line(format_args!("{end}"));
        }
        return;
    }
    let held = value.rows().len();
    if T::SHAPE != Shape::Listing || !(value.more() || shown < held) {
        return;
    }
    let noun = value
        .description()
        .map_or_else(String::new, |many| format!(" {many}"));
    if let Some(read) = value.at_least() {
        if shown >= read {
            let start = counted(shown, value.description(), value.singular());
            out.line(format_args!("{start}, and more match"));
        } else if let Some(every) = every {
            out.line(format_args!(
                "{shown} of at least {read}{noun}; `{every}` prints {read} of them"
            ));
        } else {
            out.line(format_args!("{shown} of at least {read}{noun}"));
        }
        return;
    }
    // An uncounted listing whose source holds no more rows holds every row,
    // so its rows are its total.
    let start = match value.total().or_else(|| (!value.more()).then_some(held)) {
        Some(total) => format!("{shown} of {total}{noun}"),
        None => format!(
            "{}, and more match",
            counted(shown, value.description(), value.singular())
        ),
    };
    match every {
        Some(every) => out.line(format_args!("{start}; `{every}` prints every one")),
        None => out.line(format_args!("{start}")),
    }
}

/// Returns `shown` with the noun of that many rows: the singular for one
/// row when the listing has one, `row` for one row without a description,
/// and the description or `rows` otherwise, as in `1 book` or `4 rows`.
fn counted(shown: usize, description: Option<&str>, singular: Option<&str>) -> String {
    let noun = match (shown, singular, description) {
        (1, Some(one), _) => one,
        (1, None, None) => "row",
        (_, _, Some(many)) => many,
        (_, _, None) => "rows",
    };
    format!("{shown} {noun}")
}

/// Returns the start of the cut line: `Showing {shown} of
/// {total} {description}`, with no description when there is none, or
/// `Showing {shown} {description}` without a total, with `rows` when there
/// is no description. Without a total, one shown row takes `singular`, or
/// `row` when there is no description, so the line reads `Showing 1 book`.
pub(super) fn shown_start(
    shown: usize,
    total: Option<usize>,
    description: Option<&str>,
    singular: Option<&str>,
) -> String {
    let Some(total) = total else {
        let noun = match (shown, singular, description) {
            (1, Some(one), _) => one,
            (1, None, None) => "row",
            (_, _, Some(many)) => many,
            (_, _, None) => "rows",
        };
        return format!("Showing {shown} {noun}");
    };
    match description {
        Some(description) => format!("Showing {shown} of {total} {description}"),
        None => format!("Showing {shown} of {total}"),
    }
}

/// Writes the note that describes the table when `value` is a listing with no
/// matching rows: `note: ` and `wording`, the document's own wording, or
/// `no {description} match`, such as `note: no books match`, or `note: no
/// rows match` for a listing without a description (ADR-0050). Otherwise it
/// writes nothing.
pub(super) fn write_empty_note<T: Rows>(out: &mut Printable, value: &T, wording: Option<&str>) {
    if !matches_none(value) {
        return;
    }
    match (wording, value.description()) {
        (Some(wording), _) => out.line(format_args!("note: {wording}")),
        (None, Some(description)) => out.line(format_args!("note: no {description} match")),
        (None, None) => out.line(format_args!("note: no rows match")),
    }
}

/// Returns the next steps of `value` ([`crate::Step`]) with their commands
/// rendered against `command`, in the order the listing added them. A step
/// with a call that does not resolve in `command` is left out: when a call
/// names a missing or hidden command or argument, the tool still prints its
/// result and crumbkit advertises nothing the tool hid. `finish` renders the
/// steps once, before it writes the result, so the text's `Next:` lines and
/// the JSON document's `next` name the same steps (ADR-0167).
pub(super) fn next_steps<'a, T: Rows>(
    command: &mut Command,
    value: &'a T,
) -> Vec<RenderedStep<'a>> {
    value
        .steps()
        .iter()
        .filter_map(|step| step.render(command))
        .collect()
}

/// Returns the lines of `summary`, the text of a summary's `Display`, as the
/// text prints them above the table (ADR-0158). Each line feed ends a line,
/// and a final line feed ends the last line without adding an empty one.
/// Each other control character, each Unicode format character and each line
/// or paragraph separator is
/// escaped as a table cell escapes it, and each line ends with a line feed.
/// A summary with nothing to escape is returned with at most a line feed
/// added, so it allocates no second string.
pub(super) fn summary_lines(mut summary: String) -> String {
    if !summary
        .chars()
        .any(|character| character != '\n' && is_escaped(character))
    {
        if !summary.ends_with('\n') {
            summary.push('\n');
        }
        return summary;
    }
    let body = summary.strip_suffix('\n').unwrap_or(&summary);
    let mut lines = String::with_capacity(body.len() + 1);
    for line in body.split('\n') {
        lines.push_str(&escaped(line));
        lines.push('\n');
    }
    lines
}
