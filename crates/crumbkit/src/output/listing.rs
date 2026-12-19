//! The lines that describe a listing in text: the summary lines, which print
//! on standard output above the table, and the lines that print on standard
//! error after the table, which are the footer of a listing cut short, the
//! note of a listing with no matching rows and the next step.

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
/// rows, and its source holds none that it leaves out.
pub(super) fn matches_none<T: Rows>(value: &T) -> bool {
    T::SHAPE == Shape::Listing && value.rows().is_empty() && !value.more()
}

/// Writes the footer line that describes the table when `value` is a listing
/// that leaves out rows. A listing with a total gives the count, such as
/// `Showing 4 of 6 books. --all shows every one.`, and a listing without one
/// says that more match, such as `Showing 4 books, and more match. --all
/// shows every one.`, with `rows` when it has no description. Such a
/// listing names one shown row with its singular, as in `Showing 1 book,
/// and more match.`, or as `row` when it has no description. A listing
/// whose `--limit` has a bound names it, as in `Showing 4 of 6 books.
/// --limit takes up to 100, and --all shows every one.` A listing from a
/// capped source writes [`write_capped_footer`]'s line. Otherwise it writes
/// nothing.
pub(super) fn write_footer<T: Rows>(out: &mut Printable, value: &T) {
    if !leaves_out(value) {
        return;
    }
    if let Some(read) = value.at_least() {
        write_capped_footer(out, value, read);
        return;
    }
    let total = value.total();
    let start = shown_start(
        value.rows().len(),
        total,
        value.description(),
        value.singular(),
    );
    let more = if total.is_none() {
        ", and more match"
    } else {
        ""
    };
    match value.limit_bound() {
        Some(most) => out.line(format_args!(
            "{start}{more}. --limit takes up to {most}, and --all shows every one."
        )),
        None => out.line(format_args!("{start}{more}. --all shows every one.")),
    }
}

/// Writes the footer of a listing from a capped source, whose tool read
/// `read` rows and whose source holds more (ADR-0130). While the page
/// shows fewer than `read` rows, it gives `read` as a lower bound and says
/// how many rows `--all` shows, as in `Showing 20 of at least 100 records.
/// --all shows 100 of them.`, and names the bound of `--limit` when it has
/// one. When the page shows every row that the tool read, `--all` shows
/// nothing more, so the footer reads `Showing 100 records, and more
/// match.`, with the singular or `rows` as a listing without a total uses.
fn write_capped_footer<T: Rows>(out: &mut Printable, value: &T, read: usize) {
    let shown = value.rows().len();
    if shown >= read {
        let start = shown_start(shown, None, value.description(), value.singular());
        out.line(format_args!("{start}, and more match."));
        return;
    }
    let start = match value.description() {
        Some(description) => format!("Showing {shown} of at least {read} {description}"),
        None => format!("Showing {shown} of at least {read}"),
    };
    match value.limit_bound() {
        Some(most) => out.line(format_args!(
            "{start}. --limit takes up to {most}, and --all shows {read} of them."
        )),
        None => out.line(format_args!("{start}. --all shows {read} of them.")),
    }
}

/// Returns the start of the footer and of the cut line: `Showing {shown} of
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
