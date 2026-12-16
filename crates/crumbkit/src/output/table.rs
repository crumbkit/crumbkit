//! The text table that a result prints by default.

use std::borrow::Cow;
use std::cmp::Ordering;
use std::io::{self, Write};

use serde_json::Value;

use crate::{Row, Style};

mod fit;
#[cfg(test)]
mod tests;

/// A text table of rows: each column's name in upper case as the header,
/// and the cells of each row, which `finish` builds once and can then
/// measure and write with any number of its first rows.
pub(super) struct Table<'a> {
    /// The header line and then one line of cells for each row.
    lines: Vec<Vec<Cow<'a, str>>>,
    /// For each row in order, one entry per column that reports whether the
    /// row's field holds a value other than `null`. A missing field and
    /// `null` both print `-`, and only this flag tells them apart from a
    /// string that holds `-`.
    filled: Vec<bool>,
    /// Whether a column that every written row lacks is left out, which
    /// holds when crumbkit chose the columns and not when `--fields` named
    /// them.
    omits_empty: bool,
    /// Whether each column prints in the lines last written.
    shown: Vec<bool>,
    /// The width of each column over the lines last written, kept so that
    /// writing the table again allocates nothing.
    widths: Vec<usize>,
    /// Whether each column keeps its cells whole when the table fits a
    /// terminal's width, or no entry when every column may be cut.
    uncut: Vec<bool>,
    /// The child lines that print under each row, already indented and
    /// escaped, or an empty list when the rows print none (ADR-0120).
    children: Vec<String>,
    /// Whether a blank line separates a row that has child lines from the
    /// row after it (ADR-0151).
    spaced: bool,
    /// For each row in order, one entry per column with the cell's style,
    /// or an empty list when no cell has one (ADR-0150).
    styles: Vec<Option<Style>>,
}

impl<'a> Table<'a> {
    /// Returns the table of `rows` with `columns`. Each row is a serialized
    /// row, and a cell is the row's field with the column's name.
    /// `omits_empty` is true when crumbkit chose the columns, for the
    /// compact table and `--long`, and false when `--fields` named them.
    pub(super) fn new(columns: &[&str], rows: &'a [Value], omits_empty: bool) -> Self {
        let mut lines: Vec<Vec<Cow<'a, str>>> = Vec::with_capacity(rows.len() + 1);
        lines.push(
            columns
                .iter()
                .map(|name| Cow::Owned(name.to_uppercase()))
                .collect(),
        );
        let mut filled = Vec::with_capacity(rows.len() * columns.len());
        for row in rows {
            lines.push(columns.iter().map(|name| cell(row.get(name))).collect());
            filled.extend(
                columns
                    .iter()
                    .map(|name| !matches!(row.get(name), None | Some(Value::Null))),
            );
        }
        Self {
            lines,
            filled,
            omits_empty,
            shown: vec![true; columns.len()],
            widths: vec![0; columns.len()],
            uncut: Vec::new(),
            children: Vec::new(),
            spaced: false,
            styles: Vec::new(),
        }
    }

    /// Returns the table with `styles`, one entry per column for each row
    /// in order, as [`styles`] returns them.
    pub(super) fn with_styles(mut self, styles: Vec<Option<Style>>) -> Self {
        self.styles = styles;
        self
    }

    /// Reports whether any cell of the table has a style.
    pub(super) const fn is_styled(&self) -> bool {
        !self.styles.is_empty()
    }

    /// Returns the table with `children`, the child lines that print under
    /// each row in order. They do not count toward the column widths. With
    /// `spaced`, a blank line follows a row's child lines when another row
    /// follows (ADR-0151).
    pub(super) fn with_children(mut self, children: Vec<String>, spaced: bool) -> Self {
        self.children = children;
        self.spaced = spaced;
        self
    }

    /// Writes the header and the first `rows` rows to `out`.
    ///
    /// The first line is the header, which shows each column name in upper
    /// case, and each row follows on its own line. Each column is as wide as
    /// its widest cell among the lines written, and two spaces separate the
    /// columns. A line ends with the text of its last non-empty cell, so no
    /// line ends in padding or separator spaces. A cell's own text prints
    /// unchanged, including any spaces at its end.
    ///
    /// When the table was built with `omits_empty` and writes at least one
    /// row, a column whose field is `null` or missing in every written row
    /// is left out, header included. A column that names no field of the
    /// row type is missing in every row, so it is left out too.
    /// crumbkit-test's `check_help` fails a leaf whose columns name such a
    /// field.
    ///
    /// Each row's child lines follow the row. When the table is spaced, a
    /// blank line separates a row's child lines from the next row written,
    /// so the last row written is followed by none.
    ///
    /// `width` is the number of columns that the sink gives the result,
    /// or `None` when the table prints unfitted. A table wider
    /// than `width` narrows its columns and cuts their cells, as
    /// [`fit::fit`] describes.
    ///
    /// With `styled`, each cell that has a style is written between the
    /// style's escape code and the reset, and the padding after it stays
    /// outside them. The widths count the cell's text alone, so removing
    /// the escape codes gives the table that `styled` off writes
    /// (ADR-0150).
    pub(super) fn write(
        &mut self,
        out: &mut impl Write,
        rows: usize,
        width: Option<usize>,
        styled: bool,
    ) -> io::Result<()> {
        let lines = self.lines.get(..=rows).unwrap_or(&self.lines);
        let columns = self.shown.len();
        let written = self
            .filled
            .get(..(lines.len() - 1) * columns)
            .unwrap_or(&self.filled);
        self.shown.fill(!self.omits_empty || written.is_empty());
        // `max(1)` keeps `chunks` from panicking on a table without columns,
        // whose `written` is empty.
        for row in written.chunks(columns.max(1)) {
            for (shown, &filled) in self.shown.iter_mut().zip(row) {
                *shown |= filled;
            }
        }
        // RUST-10: the width of a cell is its number of characters, and the
        // padding that `write!` adds counts characters too. This aligns text
        // whose characters each take one terminal column. CJK text and most
        // emoji take two columns and combining marks take none, so a table
        // holding them misaligns. Replace `chars().count()` and the `write!`
        // padding with the unicode-width crate when a tool needs to print
        // such text.
        self.widths.fill(0);
        for line in lines {
            for (width, cell) in self.widths.iter_mut().zip(line) {
                *width = (*width).max(cell.chars().count());
            }
        }
        // The fit sees only the columns that print, so a column left out
        // takes no width and no separator.
        let header = lines.first().map_or(&[][..], Vec::as_slice);
        let printed: Vec<usize> = (0..columns).filter(|&column| self.shown[column]).collect();
        let fitted = width.is_some_and(|width| {
            let mut widths: Vec<usize> =
                printed.iter().map(|&column| self.widths[column]).collect();
            let header: Vec<Cow<'_, str>> = printed
                .iter()
                .map(|&column| Cow::Borrowed(header[column].as_ref()))
                .collect();
            let uncut: Vec<bool> = printed
                .iter()
                .map(|&column| self.uncut.get(column).copied().unwrap_or(false))
                .collect();
            let fitted = fit::fit(&mut widths, &header, &uncut, width);
            for (&column, width) in printed.iter().zip(widths) {
                self.widths[column] = width;
            }
            fitted
        });
        for (index, line) in lines.iter().enumerate() {
            // The header is line 0, so the row before line 2 is row 0.
            let after_children = index
                .checked_sub(2)
                .and_then(|row| self.children.get(row))
                .is_some_and(|children| !children.is_empty());
            if self.spaced && after_children {
                out.write_all(b"\n")?;
            }
            // The header has no styles, and neither has a row without them.
            let line_styles = index
                .checked_sub(1)
                .filter(|_| styled)
                .and_then(|row| self.styles.get(row * columns..(row + 1) * columns))
                .unwrap_or(&[]);
            let cells = line
                .iter()
                .enumerate()
                .zip(&self.widths)
                .zip(&self.shown)
                .filter_map(|(((column, cell), &width), &shown)| {
                    let style = line_styles.get(column).copied().flatten();
                    shown.then_some((cell.as_ref(), width, style))
                });
            if fitted {
                fit::write_cut_cells(out, cells)?;
            } else {
                write_cells(out, cells)?;
            }
            // The first line is the header, which has no child lines.
            if let Some(children) = index.checked_sub(1).and_then(|row| self.children.get(row)) {
                out.write_all(children.as_bytes())?;
            }
        }
        Ok(())
    }
}

/// Writes one line of the table, as [`write_cells`] does with each cell of
/// `cells` and the width at the same position in `widths`.
pub(super) fn write_line(
    out: &mut impl Write,
    cells: &[Cow<'_, str>],
    widths: &[usize],
) -> io::Result<()> {
    write_cells(
        out,
        cells
            .iter()
            .zip(widths)
            .map(|(cell, &width)| (cell.as_ref(), width, None)),
    )
}

/// Writes one line of the table from each cell's text, its column's width
/// and its style, which wraps the text alone. Each cell starts at its
/// column's offset, which is the end of the cell before it plus that cell's
/// padding to its column's width plus two separator spaces. Those spaces are held back and written only before a
/// non-empty cell, so a line never ends in them. A cell wider than its
/// column gets no padding and moves the rest of its line right, which
/// happens only in a stream, whose widths come from the header.
fn write_cells<'c>(
    out: &mut impl Write,
    cells: impl Iterator<Item = (&'c str, usize, Option<Style>)>,
) -> io::Result<()> {
    let mut spaces = 0;
    for (cell, width, style) in cells {
        if !cell.is_empty() {
            // An empty string padded to `spaces` characters writes that many
            // spaces.
            write!(out, "{:spaces$}", "")?;
            match style.map(Style::ansi) {
                Some(ansi) => write!(out, "{}{cell}{}", ansi.render(), ansi.render_reset())?,
                None => out.write_all(cell.as_bytes())?,
            }
            spaces = 0;
        }
        spaces += width.saturating_sub(cell.chars().count()) + 2;
    }
    writeln!(out)
}

/// Returns the style of each cell of `rows` in `columns`, one entry per
/// column for each row in order, as [`Row::cell_style`] gives them, or an
/// empty list when no cell has a style, so a table without styles keeps no
/// entries.
pub(super) fn styles<'r, R: Row + 'r>(
    columns: &[&str],
    rows: impl Iterator<Item = &'r R>,
) -> Vec<Option<Style>> {
    let styles: Vec<Option<Style>> = rows
        .flat_map(|row| columns.iter().map(move |column| row.cell_style(column)))
        .collect();
    if styles.iter().all(Option::is_none) {
        return Vec::new();
    }
    styles
}

/// Returns the text of one cell. A string shows as it is, except that each
/// control character, each Unicode format character and the line and paragraph
/// separators, U+2028 and U+2029, show as their escapes,
/// such as `\n` or `\u{202e}`, so every row stays on one line in the order it
/// was written. A number or a boolean shows in its JSON form, `null` or a
/// missing field as `-`, and an array or an object as compact JSON.
pub(crate) fn cell(value: Option<&Value>) -> Cow<'_, str> {
    match value {
        None | Some(Value::Null) => Cow::Borrowed("-"),
        Some(Value::String(text)) => escape_controls(text),
        // `Value`'s `Display` writes compact JSON.
        Some(other) => Cow::Owned(other.to_string()),
    }
}

/// Returns `text` with each control character, each Unicode format character,
/// and U+2028 and U+2029, the line and paragraph separators, replaced by its
/// `char::escape_default` form, such as `\n`, `\t`, `\u{1b}`, `\u{202e}` or
/// `\u{2028}`. A control character is one of general category Cc, which
/// `char::is_control` reports. A format character is one of general category
/// Cf, such as a bidirectional override or a zero-width space, which can
/// reorder or hide text at a terminal. Some terminals and viewers start a new
/// line at a separator (ADR-0268). A string without any of them is
/// borrowed unchanged, so it costs no allocation.
pub(crate) fn escape_controls(text: &str) -> Cow<'_, str> {
    if !text.chars().any(escaped) {
        return Cow::Borrowed(text);
    }
    let mut escaped_text = String::with_capacity(text.len() + 1);
    for character in text.chars() {
        if escaped(character) {
            escaped_text.extend(character.escape_default());
        } else {
            escaped_text.push(character);
        }
    }
    Cow::Owned(escaped_text)
}

/// Reports whether `escape_controls` replaces `character` with its escape.
pub(crate) fn escaped(character: char) -> bool {
    character.is_control() || is_format(character) || matches!(character, '\u{2028}' | '\u{2029}')
}

/// Reports whether `character` is in Unicode general category Cf, a format
/// character.
fn is_format(character: char) -> bool {
    let point = u32::from(character);
    FORMAT
        .binary_search_by(|&(first, last)| {
            if last < point {
                Ordering::Less
            } else if first > point {
                Ordering::Greater
            } else {
                Ordering::Equal
            }
        })
        .is_ok()
}

/// The code-point ranges of general category Cf in Unicode 16.0, sorted, with
/// the first and last code point of each range.
///
/// RUST-10: the standard library has no test for general category Cf, and a
/// crate of Unicode tables would be a dependency for 21 ranges (ADR-0003).
/// This table is updated by hand from `UnicodeData.txt` when a new Unicode
/// version adds a format character. Until then, a format character added
/// after Unicode 16.0 prints unescaped.
const FORMAT: &[(u32, u32)] = &[
    (0x00AD, 0x00AD),
    (0x0600, 0x0605),
    (0x061C, 0x061C),
    (0x06DD, 0x06DD),
    (0x070F, 0x070F),
    (0x0890, 0x0891),
    (0x08E2, 0x08E2),
    (0x180E, 0x180E),
    (0x200B, 0x200F),
    (0x202A, 0x202E),
    (0x2060, 0x2064),
    (0x2066, 0x206F),
    (0xFEFF, 0xFEFF),
    (0xFFF9, 0xFFFB),
    (0x110BD, 0x110BD),
    (0x110CD, 0x110CD),
    (0x13430, 0x1343F),
    (0x1BCA0, 0x1BCA3),
    (0x1D173, 0x1D17A),
    (0xE0001, 0xE0001),
    (0xE0020, 0xE007F),
];
