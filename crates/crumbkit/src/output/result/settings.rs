//! The settings of a run that a result prints with.

use std::ffi::OsString;

use clap::Command;

use super::super::Run;
use super::super::layout::JsonLayout;
use crate::page::{capped, every_row};
use crate::view::View;

/// The settings of a run that a result prints with, borrowed apart from the
/// command tree, so that a write reads them while it renders a call against
/// the tree.
pub(super) struct Settings<'a> {
    /// The view that the view flags selected.
    pub(super) view: &'a View,
    /// The words that the caller typed after the program name.
    pub(super) words: &'a [OsString],
    /// Whether the text of a listing stops at `TEXT_ROWS`: the command takes
    /// `--limit` and `--all`, and the caller typed neither.
    pub(super) capped: bool,
    /// Whether the run is a dry run.
    pub(super) dry_run: bool,
    /// The layout of a whole JSON document.
    pub(super) layout: JsonLayout,
    /// The most bytes that the run prints on standard output.
    pub(super) budget: usize,
    /// The number of columns that the sink gives the result, which a text
    /// table fits, or `None` when the table prints unfitted.
    pub(super) width: Option<usize>,
    /// Whether the sink wants styles for the result, which a text table's
    /// cells then carry (ADR-0150).
    pub(super) styled: bool,
    /// The command line that prints every row of a listing, which its
    /// count line names: the caller's own with `--all` in place of any
    /// `--limit`, or `None` when the caller typed `--all`.
    pub(super) every: Option<String>,
}

impl<'a> Settings<'a> {
    /// Borrows the settings of `output` and, apart from them, its command
    /// tree, with the `width` that the sink gives the result and whether
    /// the sink wants the result `styled`.
    pub(super) fn split(
        output: &'a mut Run,
        width: Option<usize>,
        styled: bool,
    ) -> (Self, &'a mut Command) {
        let every = every_row(output.command.get_name(), &output.words);
        let settings = Self {
            view: &output.view,
            words: &output.words,
            capped: capped(&output.command, &output.words),
            dry_run: output.dry_mode,
            layout: output.json_layout,
            budget: output.budget,
            width,
            styled,
            every,
        };
        (settings, &mut output.command)
    }

    /// Reports whether the caller asked for JSON with `--json`.
    pub(super) const fn is_json(&self) -> bool {
        self.view.is_json()
    }
}
