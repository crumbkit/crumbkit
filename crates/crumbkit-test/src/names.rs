//! Fast naming check: visible commands and arguments keep one clear name.

use clap::Command;

use crate::tree::{self, argument_name};

/// Checks that visible commands and arguments in `command` do not advertise
/// duplicate visible aliases in help.
///
/// Hidden aliases are always allowed for backwards compatibility.
///
/// # Panics
///
/// Panics naming every visible alias or flag-named command found.
pub fn check_names(command: &Command) {
    let expanded = tree::expanded(command);
    let command = &*expanded;
    let mut problems = Vec::new();
    for visit in tree::walk_visible(command) {
        let path = visit.path();
        let cmd = visit.command();
        for alias in cmd.get_visible_aliases() {
            problems.push(format!("{path}: visible command alias `{alias}`"));
        }
        if let Some(flag) = cmd.get_short_flag() {
            problems.push(format!("{path}: command has short flag name `-{flag}`"));
        }
        if let Some(flag) = cmd.get_long_flag() {
            problems.push(format!("{path}: command has long flag name `--{flag}`"));
        }
        for arg in cmd.get_arguments() {
            if arg.is_hide_set() {
                continue;
            }
            let name = argument_name(arg);
            for alias in arg.get_visible_aliases().into_iter().flatten() {
                problems.push(format!("{path} {name}: visible flag alias `--{alias}`"));
            }
            for alias in arg.get_visible_short_aliases().into_iter().flatten() {
                problems.push(format!("{path} {name}: visible short alias `-{alias}`"));
            }
        }
    }
    tree::report("name rules", &problems);
}
