//! What the caller typed of the paging flags: whether the text may stop at
//! [`TEXT_ROWS`], and the command line that the count line names, which is
//! the caller's own with `--all` in place of any `--limit`.

use std::ffi::OsString;
use std::path::Path;

use clap::Command;

use crate::help::quote;
use crate::view::{Table, View};
use crate::{Quoted, QuotedPath, Run};

#[cfg(test)]
mod tests;

/// The most rows that the text of a listing prints when the caller typed
/// neither `--limit` nor `--all`. `--json` keeps every row of the page.
///
/// `commands list` prints at most this many top-level groups, and a
/// listing such as `schemas list` prints at most this many rows, or its
/// page size when that is smaller. `cargo crumbkit tool-skill draft` reads
/// it to write the paragraph that describes those commands.
pub const TEXT_ROWS: usize = 20;

/// The words that the count line prints in place of a word that a message
/// would not quote, as [`Quoted`] decides (ADR-0263).
const WITHHELD: &str = "(not quoted)";

/// Reports whether `words`, the words after the program name, hold
/// `--limit` or `--all` before any `--`.
//
// RUST-10: a value of another option that reads `--all` or `--limit`
// counts as the flag, so that run prints the page with no cap of
// `TEXT_ROWS`. clap takes such a value only after `=`, which this check
// does not read as the flag.
pub(crate) fn paged(words: &[OsString]) -> bool {
    options(words).any(|word| word == "--all" || word == "--limit" || word.starts_with("--limit="))
}

/// Reports whether `run` prints a listing's default text: the compact text
/// table, with neither `--limit` nor `--all` typed.
pub(crate) fn default_text(run: &Run) -> bool {
    *run.view() == View::Text(Table::Compact) && !paged(run.words())
}

/// Reports whether the text of a listing stops at [`TEXT_ROWS`] for a run
/// of `command` with `words`: the command that the words name takes
/// [`Page`](crate::Page)'s `--limit` and `--all`, and the caller typed
/// neither. A listing of a command without them prints every row, because
/// its caller has no `--all` to ask for the rest.
pub(crate) fn capped(command: &Command, words: &[OsString]) -> bool {
    let path = crate::command_path(command, words);
    let leaf = path
        .iter()
        .try_fold(command, |node, name| node.find_subcommand(name));
    let takes =
        |id: &str| leaf.is_some_and(|leaf| leaf.get_arguments().any(|arg| arg.get_id() == id));
    takes("limit") && takes("all") && !paged(words)
}

/// Returns the command line that prints every row, as [`every_one`] builds
/// it, or `None` when the caller already typed `--all`, so the count line
/// never names `--all` twice.
pub(crate) fn every_row(name: &str, words: &[OsString]) -> Option<String> {
    (!options(words).any(|word| word == "--all")).then(|| every_one(name, words))
}

/// Returns the text of the words before any `--`, with a word that is not
/// UTF-8 as the empty string.
fn options(words: &[OsString]) -> impl Iterator<Item = &str> {
    words
        .iter()
        .map(|word| word.to_str().unwrap_or_default())
        .take_while(|word| *word != "--")
}

/// Returns the command line that prints every row: `name`, then `words`
/// with `--all` in place of `--limit` and its value, or with `--all` added
/// before any `--` or at the end. Each word prints as a shell needs it,
/// unless a message would not quote it, as [`Quoted`] and [`QuotedPath`]
/// decide, which prints `(not quoted)` in its place, so a secret that the
/// caller typed by mistake never reaches the count line.
pub(crate) fn every_one(name: &str, words: &[OsString]) -> String {
    let mut line = name.to_owned();
    let mut added = false;
    let mut skip_value = false;
    for word in words {
        if skip_value {
            skip_value = false;
            continue;
        }
        let text = word.to_str();
        if !added && text == Some("--") {
            line.push_str(" --all");
            added = true;
        }
        if !added && (text == Some("--limit") || text.is_some_and(|t| t.starts_with("--limit="))) {
            skip_value = text == Some("--limit");
            line.push_str(" --all");
            added = true;
            continue;
        }
        line.push(' ');
        match text.filter(|text| printable(text)) {
            Some(text) => line.push_str(&quote(text)),
            None => line.push_str(WITHHELD),
        }
    }
    if !added {
        line.push_str(" --all");
    }
    line
}

/// Reports whether a message would print `word`: a flag whose name, and
/// value after `=`, would print, or a word that [`Quoted`] or
/// [`QuotedPath`] prints.
fn printable(word: &str) -> bool {
    if let Some(flag) = word.strip_prefix("--").or_else(|| word.strip_prefix('-')) {
        return match flag.split_once('=') {
            Some((name, value)) => quoted(name) && quoted(value),
            None => flag.is_empty() || quoted(flag),
        };
    }
    quoted(word)
}

/// Reports whether [`Quoted`] or [`QuotedPath`] prints `text`.
fn quoted(text: &str) -> bool {
    Quoted::new(text).is_quotable() || QuotedPath::new(Path::new(text)).is_quotable()
}
