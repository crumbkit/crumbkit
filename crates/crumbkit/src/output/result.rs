//! `write_result`, which writes a result that is not a failure in the
//! format that the output flags choose, within the output budget
//! (ADR-0046).
//!
//! A listing or a list that passes the output budget prints its first rows,
//! marked as cut short (ADR-0046). A document without the envelope writes
//! its JSON bare (ADR-0016).
//!
//! A result's final write fits its text table to the width that the sink
//! gives the result, after the output budget measured the unfitted table.
//! `finish` gives its sink the width of the terminal that standard output
//! is, and a tool gives its own sink a width with `Sink::fitted` (ADR-0121,
//! ADR-0128, ADR-0134). The same final write gives the table's cells their
//! styles, which the budget does not count either (ADR-0150).

use std::ffi::OsString;
use std::io::{self, Write};

use clap::Command;
use serde::Serialize;
use serde_json::Value;

use super::budget::{self, Cut, Over, OverBudget};
use super::columns::{columns, values};
use super::envelope::{Extras, Failures, Selected, SelectedRows, write_document};
use super::failure::PreparedFailure;
use super::layout::{self, JsonLayout};
use super::table::{self, Table};
use super::{Run, children, fields, lines, listing, problems, prose};
use crate::help::view::{Kind, Printed};
use crate::printable::Printable;
use crate::row::problems::Marks;
use crate::shown::text_cells;
use crate::sink::role::{Deliver, Message, Role};
use crate::step::RenderedStep;
use crate::view::View;
use crate::{Code, Document, Row, Rows, Shape, Spelling, codes};

mod batch;
pub(super) mod headed;
mod rerun;

/// What [`write_result`] printed of a result.
#[derive(Debug)]
pub(super) enum Answer {
    /// The whole result.
    Whole,
    /// The first rows of a listing or a list, marked as cut short with this
    /// code.
    Cut(Code<'static>),
    /// The first rows of a batch, in a table, a JSON document or the text of
    /// a headed batch. The failure of the keys left out follows the batch's
    /// own failures.
    Partial(OverBudget),
    /// Nothing, because the result does not fit in the output budget and its
    /// document does not let its first answer print. The failure prints in
    /// its place.
    Refused(OverBudget),
    /// No rows of a batch, because its first answer passes the output budget
    /// alone and its document does not let its first answer print.
    /// `first` is that answer's failure, which prints among the batch's own
    /// failures under the key at `position`, and `left_out` is the failure
    /// that names the keys after it, when there are any.
    RefusedFirst {
        position: usize,
        first: OverBudget,
        left_out: Option<OverBudget>,
    },
}

/// Delivers `value` to `sink` as the result in the format that `output`
/// chooses, within the bytes that [`Run::budget`] has left. It returns
/// what it printed and the number of bytes it wrote.
///
/// `failures` holds the failures of a batch or a prose result, which the
/// JSON document holds under `failures`, and is `None` for every other
/// result. `marks` holds the numbers of rows that report a problem and a
/// warning, which the text's notes count when there is no failure
/// (ADR-0050, ADR-0245).
///
/// A result that fits prints whole. Otherwise a listing or a list prints the
/// most rows that fit, marked as cut short. A batch prints the most rows
/// that fit, followed by one failure that names the keys left out. Its
/// first row prints even past the budget when its document always prints
/// its first answer, and is refused with its own failure when it passes
/// the budget alone otherwise. A batch that has keys it never
/// fetched prints those failures even when its rows fit. A single row or a prose
/// result prints nothing, unless its document always prints its first
/// answer, in which case it prints whole. After the result, the lines that
/// describe it are delivered as a note: in text, a listing's footer or
/// empty note, the cut line, the note of the rows that report a problem,
/// the tool's note and the `Next:` line, and with `--json`, the cut line
/// of a document without the envelope (ADR-0050). A debug build's warning
/// about a failure is delivered as a debug warning. A text table fits the
/// width that `sink` gives the result (ADR-0121, ADR-0128).
///
/// The text of a bytes result is the bytes unchanged. They print when they
/// fit, or when the document always prints its first answer, and are
/// refused otherwise, because a file cut short would look whole. A headed
/// batch's text prints as [`headed::write`] describes.
///
/// A serialization error becomes an `io::Error` of kind `InvalidData`, so it
/// is reported as a failed write. `finish` delivers the line of a dry run
/// itself, after a batch's failures.
pub(super) fn write_result<T: Rows>(
    sink: &mut dyn Deliver,
    output: &mut Run,
    spelling: Spelling,
    document: Document<T>,
    value: &T,
    failures: Option<&[PreparedFailure<'_>]>,
    marks: Marks,
) -> io::Result<(Answer, usize)> {
    let budget = output.budget();
    let code = codes::OUTPUT_OVER_BUDGET;
    if let Some(bytes) = value.bytes().filter(|_| !output.is_json()) {
        // The text of bytes is their own length, so it is measured without
        // a buffer.
        if bytes.len() > budget && !document.get_always_print_first() {
            let over = OverBudget {
                code,
                budget,
                over: Over::Whole,
            };
            return Ok((Answer::Refused(over), 0));
        }
        sink.result(bytes)?;
        return Ok((Answer::Whole, bytes.len()));
    }
    // The problem note names the exit, so the notes print only without a
    // failure.
    let marks = if failures.is_some_and(|listed| !listed.is_empty()) {
        Marks::default()
    } else {
        marks
    };
    if let Some(bytes_of) = document.headed_bytes().filter(|_| !output.is_json()) {
        let first_always = document.get_always_print_first();
        return headed::write(sink, output, value, bytes_of, marks, first_always);
    }
    // `Prepared` borrows the settings for the whole write, and the `Next:`
    // line and the failure of a batch's left-out keys render their calls
    // against the command, so the write borrows the two apart.
    let (settings, command) =
        Settings::split(output, sink.width(Role::Result), sink.styles(Role::Result));
    write_rows(
        sink, &settings, command, spelling, document, value, failures, marks,
    )
}

/// The settings of a run that a result prints with, borrowed apart from the
/// command tree, so that a write reads them while it renders a call against
/// the tree.
struct Settings<'a> {
    /// The view that the view flags selected.
    view: &'a View,
    /// The words that the caller typed after the program name.
    words: &'a [OsString],
    /// Whether the run is a dry run.
    dry_run: bool,
    /// The layout of a whole JSON document.
    layout: JsonLayout,
    /// The most bytes that the run prints on standard output.
    budget: usize,
    /// The number of columns that the sink gives the result, which a text
    /// table fits, or `None` when the table prints unfitted.
    width: Option<usize>,
    /// Whether the sink wants styles for the result, which a text table's
    /// cells then carry (ADR-0150).
    styled: bool,
}

impl<'a> Settings<'a> {
    /// Borrows the settings of `output` and, apart from them, its command
    /// tree, with the `width` that the sink gives the result and whether
    /// the sink wants the result `styled`.
    fn split(output: &'a mut Run, width: Option<usize>, styled: bool) -> (Self, &'a mut Command) {
        let settings = Self {
            view: &output.view,
            words: &output.words,
            dry_run: output.dry_mode,
            layout: output.json_layout,
            budget: output.budget,
            width,
            styled,
        };
        (settings, &mut output.command)
    }

    /// Reports whether the caller asked for JSON with `--json`.
    const fn is_json(&self) -> bool {
        self.view.is_json()
    }
}

/// Writes a result that is not bytes in text, as [`write_result`] does.
/// `command` is the tool's command, which the `Next:` line and the failure
/// of a batch's left-out keys render their calls against.
#[expect(
    clippy::too_many_arguments,
    reason = "write_result passes its own arguments on, with the command borrowed apart from the settings"
)]
fn write_rows<T: Rows>(
    sink: &mut dyn Deliver,
    settings: &Settings<'_>,
    command: &mut Command,
    spelling: Spelling,
    document: Document<T>,
    value: &T,
    failures: Option<&[PreparedFailure<'_>]>,
    marks: Marks,
) -> io::Result<(Answer, usize)> {
    let budget = settings.budget;
    let code = codes::OUTPUT_OVER_BUDGET;
    // A document without the envelope has no `next`, so it renders no step.
    let next = if settings.is_json() && !document.get_envelope().wraps() {
        Vec::new()
    } else {
        listing::next_steps(&mut *command, value)
    };
    let columns = columns(settings.view, document, value.prose().is_some());
    // The serialized rows become the cells of the text table without
    // `--json` and the selected fields of the JSON document with it, and a
    // run prints only one of the two. The rows are serialized once, so a
    // shown value writes its `Display` when the run prints text.
    // The default text of a listing serializes only the rows that it lists
    // (ADR-0138, ADR-0157). `Row::PROBLEM` decides which before the
    // text mode starts, so a problem field of a shown value is judged by
    // its JSON form.
    let rule = problems::DefaultText::of(&document, settings.view);
    let shown: Vec<&T::Row> = problems::shown(value.rows(), rule).collect();
    let serialize = || values(&columns, shown.into_iter());
    let values = if settings.is_json() {
        serialize()?
    } else {
        text_cells(serialize)?
    };
    let mut prepared = Prepared::new(settings, document, value, &columns, &values, next, marks)?;
    let listed = failures.map(Failures::of);
    let rows = prepared.rows;
    // A batch that never fetched some of its keys ends with their failure
    // even when its rows fit.
    let whole = if value.left_out(rows).is_empty() {
        budget::buffered(budget, |buffer| prepared.write(buffer, rows, None, listed))?
    } else {
        None
    };
    if let Some(bytes) = whole {
        prepared.write_measured(sink, &bytes, rows, listed)?;
        let written = bytes.len();
        prepared.send_notes(sink, rows, None);
        return Ok((Answer::Whole, written));
    }
    match T::SHAPE {
        Shape::Listing | Shape::List if rows > 0 => {
            // Only a cut listing looks up its command, so a run that fits
            // does no more work.
            let pages = T::SHAPE == Shape::Listing && budget::pages(&*command, settings.words);
            let cut = Cut {
                code: spelling.spell(code),
                budget,
                pages,
            };
            prepared.cut(sink, &cut, code)
        }
        Shape::Batch => {
            let listed = failures.unwrap_or_default();
            let rerun = rerun::Rerun::find(command, settings.words, value);
            let left_out = batch::LeftOut {
                spelling,
                command,
                code,
                budget,
                rerun,
            };
            prepared.partial(sink, listed, left_out)
        }
        Shape::Listing | Shape::List => {
            let bytes = prepared.measured_write(sink, rows, None, listed)?;
            prepared.send_notes(sink, rows, None);
            Ok((Answer::Whole, bytes))
        }
        _ if document.get_always_print_first() => {
            let bytes = prepared.measured_write(sink, rows, None, listed)?;
            prepared.send_notes(sink, rows, None);
            Ok((Answer::Whole, bytes))
        }
        shape => {
            let over = if matches!(shape, Shape::Prose | Shape::Bytes) {
                Over::Whole
            } else {
                Over::Row
            };
            Ok((Answer::Refused(OverBudget { code, budget, over }), 0))
        }
    }
}

/// A result ready to write with any number of its first rows: each part
/// that would allocate is built once, so measuring the result with each row
/// count allocates nothing more.
struct Prepared<'a, T> {
    /// The document that the result prints as with `--json`.
    document: Document<T>,
    /// The result.
    value: &'a T,
    /// The view that the view flags selected.
    view: &'a View,
    /// Whether the run is a dry run.
    dry_run: bool,
    /// The layout of the JSON document.
    layout: JsonLayout,
    /// Whether the JSON document holds every field of each row.
    full: bool,
    /// The columns that the compact JSON shows.
    columns: &'a [&'a str],
    /// Each row serialized once, or nothing when there are no columns.
    values: &'a [Value],
    /// The text table, when the result prints one.
    table: Option<Table<'a>>,
    /// The number of columns that the sink gives the result, or `None`
    /// when the table prints unfitted.
    width: Option<usize>,
    /// Whether this write is the final one, which
    /// [`Prepared::deliver_fitted`] makes for the sink. Only the final write
    /// fits the table to `width` and gives its cells their styles, because
    /// the output budget measures the result without either (ADR-0121,
    /// ADR-0150).
    final_write: bool,
    /// The text line of each row with its line feed, when the rows print
    /// their own lines in place of the table (ADR-0064).
    lines: Option<Vec<String>>,
    /// The escaped text of a prose result in text.
    prose: Option<String>,
    /// The summary lines that the text prints above the table, each
    /// escaped and ended with a line feed, or `None` when the result has no
    /// summary or its `Display` writes no text (ADR-0142, ADR-0158).
    summary: Option<String>,
    /// The next steps with their commands rendered, which the text prints
    /// as its `Next:` lines and the JSON document holds under `next`, or
    /// none when the result names no next step.
    next: Vec<RenderedStep<'a>>,
    /// The numbers of rows that report a problem and a warning, which the
    /// text's notes count, or none when the run has a failure.
    marks: Marks,
    /// The number of rows that the result prints when it fits: in the
    /// default text of a listing, the rows that it lists, and otherwise
    /// every row (ADR-0138, ADR-0157).
    rows: usize,
}

impl<'a, T: Rows> Prepared<'a, T> {
    /// Builds the parts of `value` that its format writes.
    fn new(
        settings: &Settings<'a>,
        document: Document<T>,
        value: &'a T,
        columns: &'a [&'a str],
        values: &'a [Value],
        next: Vec<RenderedStep<'a>>,
        marks: Marks,
    ) -> io::Result<Self> {
        let text = !settings.is_json();
        let prose = match value.prose() {
            Some(prose) if text => Some(prose::text(prose)?),
            _ => None,
        };
        let rule = problems::DefaultText::of(&document, settings.view);
        // The rows that print, filtered once for the lines, the children,
        // the styles and the count.
        let shown: Vec<&T::Row> = problems::shown(value.rows(), rule).collect();
        let rows = shown.len();
        let spaced = children::spaced::<T::Row>(settings.view);
        let lines = if lines::chosen::<T::Row>(settings.view) {
            Some(lines::spaced(shown.iter().copied(), spaced)?)
        } else {
            None
        };
        // A summary whose `Display` writes no text prints no summary lines,
        // so the header stays the first line (ADR-0142, ADR-0158).
        let summary = value
            .summary()
            .filter(|_| text)
            .map(ToString::to_string)
            .filter(|summary| !summary.is_empty())
            .map(listing::summary_lines);
        // A listing that holds no rows to print prints no header when its
        // summary lines stand in its place, and a default text that leaves
        // rows out prints none when it lists no row (ADR-0138, ADR-0153,
        // ADR-0157, ADR-0158).
        let left_out = problems::leaves_out(rule, rows, value.rows().len());
        let headed = rows > 0 || (!left_out && summary.is_none());
        let table = (text && value.prose().is_none() && lines.is_none() && headed).then(|| {
            let children = children::blocks(settings.view, shown.iter().copied());
            // A pipe never prints styles, so it never asks the rows for them.
            let styles = settings
                .styled
                .then(|| table::styles(columns, shown.iter().copied()));
            Table::new(columns, values, settings.view.names().is_none())
                .keeping_whole(columns, T::Row::UNCUT_COLUMNS)
                .with_children(children, spaced)
                .with_styles(styles.unwrap_or_default())
        });
        Ok(Self {
            document,
            value,
            view: settings.view,
            dry_run: settings.dry_run,
            layout: settings.layout,
            // A headed document and a row type that prints whole hold
            // every field in JSON unless `--fields` names some.
            full: settings.view.is_full()
                || ((document.is_headed() || T::Row::WHOLE) && settings.view.names().is_none()),
            columns,
            values,
            table,
            width: settings.width,
            final_write: false,
            lines,
            prose,
            summary,
            next,
            marks,
            rows,
        })
    }

    /// Writes the result with its first `shown` rows to `out`, marked with
    /// `cut` when the budget cut it short, and flushes `out`. The lines that
    /// describe the result are delivered as a note through
    /// [`Prepared::send_notes`].
    fn write(
        &mut self,
        out: &mut impl Write,
        shown: usize,
        cut: Option<&Cut>,
        failures: Option<Failures<'_>>,
    ) -> io::Result<()> {
        self.write_value(out, shown, cut, failures)?;
        out.flush()
    }

    /// Delivers the lines that describe the result with its first `shown`
    /// rows to `sink` as a note, after the result (ADR-0050).
    ///
    /// The lines are delivered as one piece, so a reader that merges the two
    /// streams never sees a note split by other output. A note is the last
    /// thing to report, so a failure to deliver it goes unreported.
    fn send_notes(&self, sink: &mut dyn Deliver, shown: usize, cut: Option<&Cut>) {
        let mut notes = Printable::default();
        self.write_notes(&mut notes, shown, cut);
        if !notes.is_empty() {
            let _ = sink.message(Message::Note, &notes);
        }
    }

    /// Sends the lines that describe a batch whose first `shown` rows print
    /// and whose later answers the output budget leaves out, as
    /// [`Prepared::send_notes`] does. The failure of the answers left out
    /// decides the exit, so the note of the rows that report a problem,
    /// which names the exit, does not print, and the tool's note does.
    fn send_notes_before_left_out(&mut self, sink: &mut dyn Deliver, shown: usize) {
        self.marks = Marks::default();
        self.send_notes(sink, shown, None);
    }

    /// Writes the lines that describe the result to `out`: in text, the cut
    /// line, or else the footer and the empty note, then the note of the
    /// rows that report a problem, the tool's note, under `--long` its long
    /// note, the `Next:` lines, and the count of the steps that only the JSON
    /// holds (ADR-0271); with `--json`, only the cut line of a document
    /// without the envelope, which has no `cut` field, and the note of a
    /// view flag that adds nothing to the JSON (ADR-0149).
    fn write_notes(&self, out: &mut Printable, shown: usize, cut: Option<&Cut>) {
        let value = self.value;
        if self.view.is_json() {
            if let Some(cut) = cut.filter(|_| !self.document.get_envelope().wraps()) {
                self.write_cut_line(out, shown, cut);
            }
            let printed = Printed::of::<T::Row, T>(Kind::Document(T::SHAPE), &self.document);
            if let Some(note) = fields::adds_nothing_note(&printed, self.view) {
                out.line(format_args!("{note}"));
            }
            return;
        }
        if let Some(cut) = cut {
            self.write_cut_line(out, shown, cut);
        } else {
            listing::write_footer(out, value);
            listing::write_empty_note(out, value, self.document.empty_note());
        }
        for note in problems::notes(self.marks, value.description()) {
            out.line(format_args!("{note}"));
        }
        if let Some(note) = value.note() {
            out.lines(note);
        }
        if let Some(note) = value.long_note().filter(|_| self.view.is_long()) {
            out.lines(note);
        }
        for step in self.next.iter().filter(|step| step.prints()) {
            step.write_lines(out);
        }
        let left_out = self.next.iter().filter(|step| !step.prints()).count();
        // A document without the envelope has no `next` to name.
        if left_out > 0 && self.document.get_envelope().wraps() {
            let steps = if left_out == 1 {
                "step is"
            } else {
                "steps are"
            };
            out.line(format_args!("{left_out} next {steps} only in --json."));
        }
    }

    /// Writes `data` with `extras` in the document's envelope, with the
    /// run's dry-run mark and the tool record's JSON layout.
    fn envelope<D: Serialize, M: Serialize>(
        &self,
        out: &mut impl Write,
        data: &D,
        extras: &Extras<'_, M>,
    ) -> io::Result<()> {
        write_document(out, self.document, self.dry_run, self.layout, data, extras)
    }

    /// Writes the result as [`Prepared::write`] does, without the line of a
    /// dry run.
    fn write_value(
        &mut self,
        out: &mut impl Write,
        shown: usize,
        cut: Option<&Cut>,
        failures: Option<Failures<'_>>,
    ) -> io::Result<()> {
        let value = self.value;
        let rows = value.rows();
        let all = shown >= rows.len();
        if self.view.is_json() && !self.document.get_envelope().wraps() {
            return self.write_unwrapped(out, shown, all);
        }
        let extras = Extras {
            total: value.total(),
            truncated: (T::SHAPE == Shape::Listing)
                .then(|| cut.is_some() || listing::leaves_out(value)),
            summary: value.summary(),
            next: (!self.next.is_empty()).then_some(self.next.as_slice()),
            cut,
            failures,
        };
        if let Some(bytes) = value.bytes() {
            return if self.view.is_json() {
                self.envelope(out, value, &extras)
            } else {
                out.write_all(bytes)
            };
        }
        if value.prose().is_some() {
            return match &self.prose {
                Some(text) => out.write_all(text.as_bytes()),
                None => self.envelope(out, value, &extras),
            };
        }
        if self.view.is_json() && self.full {
            // Serializing the rows directly keeps every field in its
            // declaration order.
            return match rows.get(..shown) {
                Some(first) if !all => self.envelope(out, &first, &extras),
                _ => self.envelope(out, value, &extras),
            };
        }
        if self.view.is_json() {
            // A single row's `data` is an object, and a list's is an array
            // even when it holds one row.
            return match self.values {
                [single] if T::SHAPE == Shape::Row => {
                    let selected = Selected {
                        row: single,
                        columns: self.columns,
                    };
                    self.envelope(out, &selected, &extras)
                }
                list => {
                    let selected = SelectedRows {
                        rows: list.get(..shown).unwrap_or(list),
                        columns: self.columns,
                    };
                    self.envelope(out, &selected, &extras)
                }
            };
        }
        if failures.is_some() && shown.min(rows.len()) == 0 {
            // A batch in which no id worked prints no table, so the caller
            // sees only its failure messages.
            return Ok(());
        }
        if let Some(summary) = &self.summary {
            out.write_all(summary.as_bytes())?;
        }
        if let Some(table) = &mut self.table {
            let width = self.width.filter(|_| self.final_write);
            table.write(out, shown, width, self.final_write)?;
        }
        for line in self.lines.iter().flatten().take(shown) {
            out.write_all(line.as_bytes())?;
        }
        Ok(())
    }

    /// Writes the most first rows of a listing or a list that fit in the
    /// budget of `cut`, marked as cut short with `cut`, whose code is
    /// `code`. A document that always prints its first answer prints at
    /// least one row.
    fn cut(
        &mut self,
        sink: &mut dyn Deliver,
        cut: &Cut,
        code: Code<'static>,
    ) -> io::Result<(Answer, usize)> {
        let rows = self.rows;
        let budget = cut.budget;
        let low = usize::from(self.document.get_always_print_first());
        let mut fits = |shown| {
            let bytes = budget::measure(|counter| self.write(counter, shown, Some(cut), None))?;
            Ok(bytes <= budget)
        };
        let shown = budget::largest(low, rows - 1, &mut fits)?;
        if shown == 0 && !fits(0)? {
            // Even the result without rows passes the budget, as a long
            // summary can, so the result is refused as a single row is.
            let over = OverBudget {
                code,
                budget,
                over: Over::Row,
            };
            return Ok((Answer::Refused(over), 0));
        }
        let bytes = self.measured_write(sink, shown, Some(cut), None)?;
        self.send_notes(sink, shown, Some(cut));
        Ok((Answer::Cut(code), bytes))
    }

    /// Writes the line that says the budget cut the result short to `out`.
    fn write_cut_line(&self, out: &mut Printable, shown: usize, cut: &Cut) {
        let listing = T::SHAPE == Shape::Listing;
        // A list holds every row it has, and a listing without a total has
        // no count to give.
        let total = match self.value.total() {
            None if !listing => Some(self.value.rows().len()),
            total => total,
        };
        budget::write_cut_line(
            out,
            shown,
            total,
            self.value.description(),
            self.value.singular(),
            cut.budget,
            cut.pages,
        );
    }

    /// Measures the result as [`Prepared::write`] writes it, then delivers
    /// it to `sink` as [`Prepared::deliver_fitted`] does, and returns the
    /// number of bytes measured. The budget counts the unfitted table, so
    /// the rows that print never depend on the terminal.
    fn measured_write(
        &mut self,
        sink: &mut dyn Deliver,
        shown: usize,
        cut: Option<&Cut>,
        failures: Option<Failures<'_>>,
    ) -> io::Result<usize> {
        let bytes = budget::measure(|counter| self.write(counter, shown, cut, failures))?;
        self.deliver_fitted(sink, bytes, shown, cut, failures)?;
        Ok(bytes)
    }

    /// Composes the result with its first `shown` rows as
    /// [`Prepared::write`] writes it, with the text table fitted to the
    /// width that `sink` gives the result (ADR-0121) and its cells in their
    /// styles when the sink wants styles (ADR-0150), and delivers it to
    /// `sink` as the result in one piece. `measured` is the number of bytes
    /// of the unfitted result, which the fitted result does not pass.
    fn deliver_fitted(
        &mut self,
        sink: &mut dyn Deliver,
        measured: usize,
        shown: usize,
        cut: Option<&Cut>,
        failures: Option<Failures<'_>>,
    ) -> io::Result<()> {
        let mut piece = Vec::with_capacity(measured);
        self.final_write = true;
        let written = self.write(&mut piece, shown, cut, failures);
        self.final_write = false;
        written?;
        sink.result(&piece)
    }

    /// Delivers `measured`, the bytes that [`Prepared::write`] wrote for the
    /// whole result, to `sink` as the result. A text table that the sink
    /// gives a width, or whose cells have styles, is composed again fitted
    /// to that width and with those styles (ADR-0150).
    fn write_measured(
        &mut self,
        sink: &mut dyn Deliver,
        measured: &[u8],
        shown: usize,
        failures: Option<Failures<'_>>,
    ) -> io::Result<()> {
        let decorated = self
            .table
            .as_ref()
            .is_some_and(|table| self.width.is_some() || table.is_styled());
        if decorated {
            return self.deliver_fitted(sink, measured.len(), shown, None, failures);
        }
        sink.result(measured)
    }

    /// Writes the JSON of a document without the envelope with its first
    /// `shown` rows, or the whole result when `all` is set (ADR-0016).
    ///
    /// Without `--fields`, the whole result prints as its type serializes it,
    /// so a command prints an existing document unchanged, and its first
    /// rows print as an array. With `--fields`, only those fields of each row
    /// print, in that order, as an object for a single row and as an array
    /// otherwise.
    fn write_unwrapped(&self, out: &mut impl Write, shown: usize, all: bool) -> io::Result<()> {
        let rows = self.value.rows();
        if self.view.names().is_none() {
            return match rows.get(..shown) {
                Some(first) if !all => layout::write(out, first, self.layout),
                _ => layout::write(out, self.value, self.layout),
            };
        }
        match self.values {
            [single] if T::SHAPE == Shape::Row => {
                let selected = Selected {
                    row: single,
                    columns: self.columns,
                };
                layout::write(out, &selected, self.layout)
            }
            list => {
                let selected = SelectedRows {
                    rows: list.get(..shown).unwrap_or(list),
                    columns: self.columns,
                };
                layout::write(out, &selected, self.layout)
            }
        }
    }
}
