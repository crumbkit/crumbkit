//! The word `help`, which crumbkit answers in place of clap by asking clap
//! for the long help of the command it names.

use std::ffi::OsString;

use clap::Command;

use super::walk::{Kind, Words};

#[cfg(test)]
mod tests;

/// Returns the positions in `args`, the command line with the program name
/// first, of the words after the word `help` at `position` that name
/// something: a command, or a word that clap refuses.
fn naming_words(command: &Command, args: &[OsString], position: usize) -> Vec<usize> {
    let mut reader = Words::new(command);
    let mut naming = Vec::new();
    for (index, word) in args.iter().enumerate().skip(1) {
        match reader.read(word) {
            Kind::End => break,
            Kind::Flag | Kind::Value(_) => continue,
            Kind::Name => {}
        }
        if index > position {
            naming.push(index);
        }
        if let Some(subcommand) = reader.current.find_subcommand(word) {
            reader.enter(subcommand);
        }
    }
    naming
}

/// Turns `help` at `position` into a request for clap's long help.
pub(super) fn ask_for_help(command: &Command, args: &mut Vec<OsString>, position: usize) {
    let place = naming_words(command, args, position)
        .last()
        .map_or(position, |&last| last);
    args.insert(place + 1, OsString::from("--help"));
    args.remove(position);
}

/// Returns the words after the program name in `args` without the word
/// `help` at `position`.
pub(super) fn without_help(args: &[OsString], position: usize) -> Vec<OsString> {
    args.iter()
        .enumerate()
        .skip(1)
        .filter(|&(index, _)| index != position)
        .map(|(_, word)| word.clone())
        .collect()
}
