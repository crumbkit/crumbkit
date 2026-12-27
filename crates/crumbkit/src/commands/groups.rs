//! The default text of `commands list`: one row for each top-level group
//! with the number of commands under it, in place of one row for each
//! command.

use clap::Command;

use super::{CommandsList, LIST_PATH};
use crate::listing::InPlace;
use crate::page::{TEXT_ROWS, paged};
use crate::view::{Table, View};
use crate::{Run, Tool};

#[cfg(test)]
mod tests;

/// The most columns that a row of the table takes.
const WIDTH: usize = 80;

/// Reports whether `commands list` prints the table of groups: the run
/// prints the default text, and the caller typed no `PATH`, `--limit` or
/// `--all`. Every other run prints one row for each command.
pub(super) fn wanted(run: &Run, args: &CommandsList) -> bool {
    args.path.is_empty() && *run.view() == View::Text(Table::Compact) && !paged(run.words())
}

/// Returns the command whose subcommands are the groups: the tool's help
/// root, such as `cargo crumbkit` for a cargo subcommand, or else `root`.
pub(super) fn base<'a>(root: &'a Command, tool: &Tool) -> &'a Command {
    tool.get_help()
        .root_for(root, LIST_PATH)
        .iter()
        .try_fold(root, |node, name| node.find_subcommand(name))
        .unwrap_or(root)
}

/// Returns the table of the top-level groups of `root`: a header, then
/// one row for each visible command one level below the root, at most
/// [`TEXT_ROWS`] of them, with the number of visible commands under it, or
/// 1 for a command with no subcommands, and its about text cut to fit 80
/// columns. A tool with more groups ends the table with the line that
/// counts them and names `every`, the command line that prints all `total`
/// commands.
pub(super) fn table(root: &Command, total: usize, every: &str) -> InPlace {
    let groups: Vec<(&str, usize, String)> = root
        .get_subcommands()
        .filter(|command| !command.is_hide_set())
        .map(|command| {
            let under = below(command);
            let about = command
                .get_about()
                .map(ToString::to_string)
                .unwrap_or_default();
            (command.get_name(), under.max(1), about)
        })
        .collect();
    let name_width = groups
        .iter()
        .map(|(name, _, _)| name.chars().count())
        .max()
        .unwrap_or(0)
        .max("GROUP".len());
    let mut text = String::new();
    let mut row = |name: &str, count: &str, about: &str| {
        let line = format!("{name:<name_width$}  {count:>8}  {about}");
        text.push_str(&cut(line.trim_end()));
        text.push('\n');
    };
    row("GROUP", "COMMANDS", "ABOUT");
    for (name, count, about) in groups.iter().take(TEXT_ROWS) {
        row(name, &count.to_string(), about);
    }
    let end = (groups.len() > TEXT_ROWS).then(|| {
        format!(
            "{TEXT_ROWS} of {} groups; `{every}` prints all {total} commands",
            groups.len()
        )
    });
    InPlace { text, end }
}

/// Returns the number of visible commands below `command`, leaving out a
/// hidden command and everything below it.
fn below(command: &Command) -> usize {
    command
        .get_subcommands()
        .filter(|command| !command.is_hide_set())
        .map(|command| 1 + below(command))
        .sum()
}

/// Returns `line` when it is at most [`WIDTH`] characters, and otherwise
/// its first `WIDTH - 1` characters followed by `…`.
fn cut(line: &str) -> String {
    if line.chars().count() <= WIDTH {
        return line.to_owned();
    }
    let mut cut: String = line.chars().take(WIDTH - 1).collect();
    cut.push('…');
    cut
}
