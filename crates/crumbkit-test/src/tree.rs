//! Command-tree walk helpers shared across crumbkit-test checks.

use std::borrow::Cow;

use clap::{Arg, Command};

/// Returns `command` with every lazy group expanded, for a check to walk.
pub(crate) fn expanded(command: &Command) -> Cow<'_, Command> {
    crumbkit::expanded_clone(command).map_or(Cow::Borrowed(command), Cow::Owned)
}

/// One command that a walk visits.
pub(crate) struct Visit<'a> {
    command: &'a Command,
    path: String,
}

impl<'a> Visit<'a> {
    pub(crate) fn command(&self) -> &'a Command {
        self.command
    }

    pub(crate) fn path(&self) -> &str {
        &self.path
    }

    pub(crate) fn below(&self) -> &str {
        self.path.split_once(' ').map_or("", |(_, below)| below)
    }
}

/// Returns `root` and every command below it, in depth-first order.
pub(crate) fn walk(root: &Command) -> Vec<Visit<'_>> {
    walk_tree(root, true)
}

/// Returns `root` and every visible command below it, leaving out hidden
/// commands and everything below them.
pub(crate) fn walk_visible(root: &Command) -> Vec<Visit<'_>> {
    walk_tree(root, false)
}

fn walk_tree(root: &Command, hidden: bool) -> Vec<Visit<'_>> {
    let mut visits = Vec::new();
    visit(root, root.get_name(), 0, hidden, &mut visits);
    visits
}

fn visit<'a>(
    command: &'a Command,
    path: &str,
    depth: usize,
    hidden: bool,
    visits: &mut Vec<Visit<'a>>,
) {
    if depth > 0 && !hidden && command.is_hide_set() {
        return;
    }
    visits.push(Visit {
        command,
        path: path.to_owned(),
    });
    for subcommand in command.get_subcommands() {
        let path = format!("{path} {}", subcommand.get_name());
        visit(subcommand, &path, depth + 1, hidden, visits);
    }
}

/// Returns the command that `path` leads to from `root`.
pub(crate) fn find<'a, 'n>(
    root: &'a Command,
    path: impl IntoIterator<Item = &'n str>,
) -> Option<&'a Command> {
    let mut command = root;
    for name in path {
        command = command
            .get_subcommands()
            .find(|subcommand| subcommand.get_name() == name)?;
    }
    Some(command)
}

/// Returns the display name a caller types for `arg`.
pub(crate) fn argument_name(arg: &Arg) -> String {
    if let Some(long) = arg.get_long() {
        format!("--{long}")
    } else if let Some(short) = arg.get_short() {
        format!("-{short}")
    } else {
        arg.get_id().to_string()
    }
}

/// Reports whether `arg` takes values on the command line.
pub(crate) fn takes_values(arg: &Arg) -> bool {
    arg.get_action().takes_values() && arg.get_num_args().is_none_or(|range| range.takes_values())
}

/// Panics when `problems` is non-empty, naming each problem on its own line.
pub(crate) fn report(rules: &str, problems: &[String]) {
    assert!(
        problems.is_empty(),
        "the command tree breaks crumbkit's {rules}:\n{}",
        problems.join("\n")
    );
}
