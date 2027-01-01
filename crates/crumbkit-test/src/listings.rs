//! Listings check: every `list` leaf supports `--limit` and `--all`.

use clap::{Arg, ArgAction, Command};

use crate::tree::{self, takes_values};

/// Checks that every `list` leaf command in `command` accepts `--limit` and
/// `--all`, skipping any command paths listed in `skip` (for example
/// `&["plugins list"]`).
///
/// # Panics
///
/// Panics naming every `list` command missing `--limit` or `--all`.
pub fn check_listings(command: &Command, skip: &[&str]) {
    let expanded = tree::expanded(command);
    let command = &*expanded;
    let mut problems = Vec::new();
    for visit in tree::walk(command) {
        let cmd = visit.command();
        if cmd.has_subcommands() || cmd.get_name() != "list" {
            continue;
        }
        let below = visit.below();
        if skip.contains(&below) {
            continue;
        }
        let path = visit.path();
        if !cmd.get_arguments().any(is_limit) {
            problems.push(format!("{path}: missing `--limit <N>`"));
        }
        if !cmd.get_arguments().any(is_all) {
            problems.push(format!("{path}: missing `--all`"));
        }
    }
    tree::report("listing rules", &problems);
}

fn is_limit(arg: &Arg) -> bool {
    arg.get_long() == Some("limit") && takes_values(arg)
}

fn is_all(arg: &Arg) -> bool {
    arg.get_long() == Some("all") && matches!(arg.get_action(), ArgAction::SetTrue)
}
