//! How a stream writes one item to its line.

use std::borrow::Cow;
use std::io::{self, Write};

use super::Streaming;
use crate::Row;
use crate::output::envelope::{Extras, Selected, write_document};
use crate::output::{JsonLayout, children, lines, table, unwrapped};
use crate::shown::text_cells;

impl<R: Row, O: Write, W: Write> Streaming<R, O, W> {
    /// Writes `item` to the line, in the format that the flags choose.
    pub(super) fn render(&mut self, item: &R) -> io::Result<()> {
        let line = &mut self.line;
        if self.view.is_json() && !self.document.get_envelope().wraps() {
            return unwrapped::write_json(line, self.view.fields(), item);
        }
        if self.view.is_json() && self.full {
            // Serializing the item directly keeps every field in its
            // declaration order.
            return write_document(
                line,
                self.document,
                self.dry_run,
                JsonLayout::OneLine,
                item,
                &Extras::none(),
            );
        }
        if lines::chosen::<R>(&self.view) {
            let (own, block) = lines::line(item)?;
            line.extend_from_slice(own.as_bytes());
            line.extend_from_slice(block.as_bytes());
            return Ok(());
        }
        // The serialized row becomes the selected fields of the JSON line
        // with `--json` and the cells of the text line without it, so a
        // shown value writes its `Display` only in text.
        let serialize = || serde_json::to_value(item);
        let row = if self.view.is_json() {
            serialize()?
        } else {
            text_cells(serialize)?
        };
        if self.view.is_json() {
            let selected = Selected {
                row: &row,
                columns: &self.columns,
            };
            write_document(
                line,
                self.document,
                self.dry_run,
                JsonLayout::OneLine,
                &selected,
                &Extras::none(),
            )
        } else {
            let cells: Vec<Cow<'_, str>> = self
                .columns
                .iter()
                .map(|name| table::cell(row.get(name.as_ref()), R::empty_cell(name)))
                .collect();
            table::write_line(line, &cells, &self.widths)?;
            if children::chosen::<R>(&self.view) {
                line.extend_from_slice(children::block(item, self.view.is_long()).as_bytes());
            }
            Ok(())
        }
    }
}
