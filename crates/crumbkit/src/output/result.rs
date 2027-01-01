//! `write_result`, which writes a result that is not a failure in the
//! format that the output flags choose.
//!
//! A document without the envelope writes its JSON bare. A text table fits
//! the width that the sink gives the result and applies cell styles when the
//! sink wants them.

use std::io::{self, Write};

use serde::Serialize;
use serde_json::Value;

use super::columns::{columns, values};
use super::envelope::{Extras, Selected, SelectedRows, write_document};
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
use crate::{Document, Row, Rows, Shape};

mod settings;

use settings::Settings;

/// Delivers `value` to `sink` as the result in the format that `output`
/// chooses.
pub(super) fn write_result<T: Rows>(
    sink: &mut dyn Deliver,
    output: &mut Run,
    document: Document<T>,
    value: &T,
    failures: Option<&[PreparedFailure<'_>]>,
    marks: Marks,
) -> io::Result<()> {
    // The problem note names the exit, so the notes print only without a
    // failure.
    let marks = if failures.is_some_and(|listed| !listed.is_empty()) {
        Marks::default()
    } else {
        marks
    };
    let (settings, command) =
        Settings::split(output, sink.width(Role::Result), sink.styles(Role::Result));
    // A document without the envelope has no `next`, so it renders no step.
    let next = if settings.is_json() && !document.get_envelope().wraps() {
        Vec::new()
    } else {
        listing::next_steps(command, value)
    };
    let columns = columns(settings.view, document, value.prose().is_some());
    let rule = problems::DefaultText::of(&document, settings.view, settings.capped);
    let printed = listing::printed(value, !settings.is_json());
    let shown: Vec<&T::Row> = problems::shown(printed, rule).collect();
    let serialize = || values(&columns, shown.iter().copied());
    let serialized = if settings.is_json() {
        serialize()?
    } else {
        text_cells(serialize)?
    };
    let mut prepared = Prepared::new(
        &settings,
        document,
        value,
        &columns,
        &serialized,
        &shown,
        rule,
        next,
        marks,
    )?;
    let mut piece = Vec::new();
    prepared.write_value(&mut piece, failures)?;
    sink.result(&piece)?;
    prepared.send_notes(sink);
    Ok(())
}

/// A result ready to write in its chosen format.
struct Prepared<'a, T> {
    document: Document<T>,
    value: &'a T,
    view: &'a View,
    dry_run: bool,
    layout: JsonLayout,
    full: bool,
    columns: &'a [&'a str],
    values: &'a [Value],
    table: Option<Table<'a>>,
    width: Option<usize>,
    lines: Option<Vec<String>>,
    prose: Option<String>,
    summary: Option<String>,
    next: Vec<RenderedStep<'a>>,
    marks: Marks,
    rows: usize,
    count_line: (usize, Option<String>),
}

impl<'a, T: Rows> Prepared<'a, T> {
    #[expect(
        clippy::too_many_arguments,
        reason = "collects the parts of write_result once before writing"
    )]
    fn new(
        settings: &Settings<'a>,
        document: Document<T>,
        value: &'a T,
        columns: &'a [&'a str],
        values: &'a [Value],
        shown: &[&'a T::Row],
        rule: Option<problems::DefaultText>,
        next: Vec<RenderedStep<'a>>,
        marks: Marks,
    ) -> io::Result<Self> {
        let text = !settings.is_json();
        let prose = match value.prose() {
            Some(prose) if text => Some(prose::text(prose)?),
            _ => None,
        };
        let rows = shown.len();
        let spaced = children::spaced::<T::Row>(settings.view);
        let lines = if lines::chosen::<T::Row>(settings.view) {
            Some(lines::spaced(shown.iter().copied(), spaced)?)
        } else {
            None
        };
        let summary = value
            .summary()
            .filter(|_| text)
            .map(ToString::to_string)
            .or_else(|| listing::in_place(value, text))
            .filter(|summary| !summary.is_empty())
            .map(listing::summary_lines);
        let left_out = problems::leaves_out(rule, rows, value.rows().len());
        let headed = rows > 0 || (!left_out && summary.is_none());
        let table = (text && value.prose().is_none() && lines.is_none() && headed).then(|| {
            let children = children::blocks(settings.view, shown.iter().copied());
            let of_rows = || table::styles(columns, shown.iter().copied());
            let styles = settings.styled.then(of_rows);
            let chosen = settings.view.names().is_none();
            Table::new(columns, values, chosen, T::Row::empty_cell)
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
            full: settings.view.is_full() || (T::Row::WHOLE && settings.view.names().is_none()),
            columns,
            values,
            table,
            width: settings.width,
            lines,
            prose,
            summary,
            next,
            marks,
            rows,
            count_line: (
                problems::DefaultText::counted(rule, value.rows().len()),
                settings.every.clone(),
            ),
        })
    }

    fn send_notes(&self, sink: &mut dyn Deliver) {
        let mut notes = Printable::for_message(sink, Message::Note);
        self.write_notes(&mut notes);
        if !notes.is_empty() {
            let _ = sink.message(Message::Note, &notes);
        }
    }

    fn write_notes(&self, out: &mut Printable) {
        let value = self.value;
        if self.view.is_json() {
            let printed = Printed::of::<T::Row, T>(Kind::Document(T::SHAPE), &self.document);
            if let Some(note) = fields::adds_nothing_note(&printed, self.view) {
                out.line(format_args!("{note}"));
            }
            return;
        }
        listing::write_count_line(out, value, self.count_line.0, self.count_line.1.as_deref());
        listing::write_empty_note(out, value, self.document.empty_note());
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
        if left_out > 0 && self.document.get_envelope().wraps() {
            let steps = if left_out == 1 {
                "step is"
            } else {
                "steps are"
            };
            out.line(format_args!("{left_out} next {steps} only in --json."));
        }
    }

    fn envelope<D: Serialize, M: Serialize>(
        &self,
        out: &mut impl Write,
        data: &D,
        extras: &Extras<'_, M>,
    ) -> io::Result<()> {
        write_document(out, self.document, self.dry_run, self.layout, data, extras)
    }

    fn write_value(
        &mut self,
        out: &mut impl Write,
        failures: Option<&[PreparedFailure<'_>]>,
    ) -> io::Result<()> {
        let value = self.value;
        let rows = value.rows();
        let shown = self.rows;
        if self.view.is_json() && !self.document.get_envelope().wraps() {
            return self.write_unwrapped(out);
        }
        let extras = Extras {
            total: value.total(),
            truncated: (T::SHAPE == Shape::Listing).then(|| listing::leaves_out(value)),
            summary: value.summary(),
            next: (!self.next.is_empty()).then_some(self.next.as_slice()),
            failures,
        };
        if value.prose().is_some() {
            return match &self.prose {
                Some(text) => out.write_all(text.as_bytes()),
                None => self.envelope(out, value, &extras),
            };
        }
        if self.view.is_json() && self.full {
            return self.envelope(out, value, &extras);
        }
        if self.view.is_json() {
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
            return Ok(());
        }
        if let Some(summary) = &self.summary {
            out.write_all(summary.as_bytes())?;
        }
        if let Some(table) = &mut self.table {
            table.write(out, shown, self.width, true)?;
        }
        for line in self.lines.iter().flatten().take(shown) {
            out.write_all(line.as_bytes())?;
        }
        Ok(())
    }

    fn write_unwrapped(&self, out: &mut impl Write) -> io::Result<()> {
        if self.view.names().is_none() {
            return layout::write(out, self.value, self.layout);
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
                    rows: list,
                    columns: self.columns,
                };
                layout::write(out, &selected, self.layout)
            }
        }
    }
}
