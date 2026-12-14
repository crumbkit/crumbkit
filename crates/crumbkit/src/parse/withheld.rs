//! The message that a refusal prints in place of clap's once the tool
//! withholds the words that the caller typed (ADR-0266).
//!
//! Each message is a fixed sentence for clap's kind of error. It names a
//! flag, an argument or a subcommand only when a command on the walked path
//! declares it and does not hide it, so no word that the caller typed
//! reaches it.

use clap::error::{ContextKind, ContextValue, ErrorKind};
use clap::{Arg, Command};

use super::message::{possible_values, refusal_message};
use super::suggestion;
use crate::page::LimitAbove;
use crate::refusal::Refusal;

#[cfg(test)]
mod tests;

/// Returns the message of a refusal of a command line that clap refused
/// with `error` at the command at `path` of `command`, the names of the
/// subcommands from the root, without any word that the caller typed.
///
/// A flag given no value is refused as needing a value, as in "`--slug`
/// needs a value", in place of the sentence for a value that the flag does
/// not take.
///
/// A refusal of a command line that stops at a command that needs more
/// keeps the message that names the command and its visible subcommands,
/// because that message holds only declared names.
pub(super) fn message(command: &Command, path: &[String], error: &clap::Error) -> String {
    let commands = commands(command, path);
    let named = |kind| declared(error.get(kind), &commands).map(name);
    let either = |found: Option<String>, named: &str, unnamed: &str| match found {
        Some(name) => named.replace("{}", &format!("`{name}`")),
        None => unnamed.to_owned(),
    };
    let invalid = named(ContextKind::InvalidArg);
    match error.kind() {
        ErrorKind::UnknownArgument => tip(
            format!("a word is not one that `{}` takes", line(&commands)),
            suggestion::nearest_flag(command, path, error)
                .map(|arg| format!("a similar argument exists: `{}`", name(arg))),
        ),
        ErrorKind::InvalidSubcommand => tip(
            format!("a word names no subcommand of `{}`", line(&commands)),
            similar_subcommands(&commands, error),
        ),
        ErrorKind::InvalidValue => tip(
            if empty_value(error) {
                either(invalid, "{} needs a value", "an argument needs a value")
            } else {
                either(
                    invalid,
                    "the value of {} is not one that it takes",
                    "a value is not one that its argument takes",
                )
            },
            declared(error.get(ContextKind::InvalidArg), &commands)
                .and_then(possible_values)
                .map(|values| values.trim_matches(['[', ']']).to_owned()),
        ),
        ErrorKind::ValueValidation => tip(
            either(
                invalid,
                "the value of {} is not valid",
                "a value is not valid for its argument",
            ),
            limit_above(error).map(|most| format!("it takes at most {most}")),
        ),
        ErrorKind::TooManyValues => either(
            invalid,
            "{} got more values than it takes",
            "an argument got more values than it takes",
        ),
        ErrorKind::TooFewValues | ErrorKind::WrongNumberOfValues => either(
            invalid,
            "{} got the wrong number of values",
            "an argument got the wrong number of values",
        ),
        ErrorKind::NoEquals => either(
            invalid,
            "{} takes its value after `=`",
            "an argument takes its value after `=`",
        ),
        ErrorKind::ArgumentConflict => conflict(error, &commands),
        ErrorKind::MissingRequiredArgument => missing(error, &commands),
        ErrorKind::InvalidUtf8 => "a word is not valid UTF-8".to_owned(),
        ErrorKind::MissingSubcommand | ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand => {
            refusal_message(command, path, error)
        }
        _ => "the command line was refused".to_owned(),
    }
}

/// Returns the message of `refusal`, a refusal of a view flag that crumbkit
/// words itself, without the value that the caller typed. A refusal that
/// names a typed value, as an unknown `--fields` name does, says only that
/// its flag names a value that the command does not take. Every other
/// refusal of a view flag keeps its message, which holds no typed word.
pub(super) fn view_message(refusal: &Refusal) -> String {
    match (refusal.field("argument"), refusal.field("value")) {
        (Some(flag), Some(_)) => format!("`{flag}` names a value that this command does not take"),
        _ => refusal.message().to_owned(),
    }
}

/// Returns `command` and each command on `path` below it, the root first.
/// A name of `path` that names no subcommand ends the list there.
fn commands<'a>(command: &'a Command, path: &[String]) -> Vec<&'a Command> {
    let mut commands = vec![command];
    for name in path {
        match commands.last().and_then(|node| node.find_subcommand(name)) {
            Some(subcommand) => commands.push(subcommand),
            None => break,
        }
    }
    commands
}

/// Returns the names of `commands` separated by spaces, as in `tool people`.
fn line(commands: &[&Command]) -> String {
    commands
        .iter()
        .map(|command| command.get_name())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Returns `sentence` followed by `tip` after `; `, or `sentence` alone
/// when there is no tip.
fn tip(sentence: String, tip: Option<String>) -> String {
    match tip {
        Some(tip) => format!("{sentence}; {tip}"),
        None => sentence,
    }
}

/// Returns the visible argument that `context`, an argument that clap's
/// error names as it displays it, such as `--role <role>` or `<email>`,
/// names: an argument of the last of `commands`, or a global argument of a
/// command above it. It returns `None` for a hidden argument, for an
/// argument that no command on the path declares and for no context.
fn declared<'a>(context: Option<&ContextValue>, commands: &[&'a Command]) -> Option<&'a Arg> {
    let text = match context? {
        ContextValue::String(text) => text,
        ContextValue::Strings(texts) if texts.len() == 1 => texts.first()?,
        _ => return None,
    };
    find(text, commands)
}

/// Returns the visible argument that clap displays as `text` among the
/// arguments of the last of `commands` and the global arguments above it,
/// nearest first, or `None`.
fn find<'a>(text: &str, commands: &[&'a Command]) -> Option<&'a Arg> {
    let (last, above) = commands.split_last()?;
    last.get_arguments()
        .chain(
            above
                .iter()
                .rev()
                .flat_map(|command| command.get_arguments())
                .filter(|arg| arg.is_global_set()),
        )
        .find(|arg| arg.to_string() == text)
        .filter(|arg| !arg.is_hide_set())
}

/// Returns the name that a message gives `arg`: its long flag, such as
/// `--role`, or else its short flag, such as `-r`, or else clap's display
/// of a positional argument, such as `<email>`.
fn name(arg: &Arg) -> String {
    match (arg.get_long(), arg.get_short()) {
        (Some(long), _) => format!("--{long}"),
        (None, Some(short)) => format!("-{short}"),
        (None, None) => arg.to_string(),
    }
}

/// Returns the tip that names the visible subcommands of the last of
/// `commands` that clap suggests in `error`, or `None` when it suggests
/// none that the command declares and shows.
fn similar_subcommands(commands: &[&Command], error: &clap::Error) -> Option<String> {
    let Some(ContextValue::Strings(names)) = error.get(ContextKind::SuggestedSubcommand) else {
        return None;
    };
    let last = commands.last()?;
    let mut real: Vec<String> = Vec::new();
    for name in names {
        if let Some(subcommand) = last.find_subcommand(name)
            && !subcommand.is_hide_set()
        {
            let quoted = format!("`{}`", subcommand.get_name());
            if !real.contains(&quoted) {
                real.push(quoted);
            }
        }
    }
    match real.len() {
        0 => None,
        1 => Some(format!("a similar subcommand exists: {}", real.join(""))),
        _ => Some(format!(
            "some similar subcommands exist: {}",
            real.join(", ")
        )),
    }
}

/// Returns whether `error` refused a flag given no value: clap reports that
/// as an invalid value whose value is the empty string.
fn empty_value(error: &clap::Error) -> bool {
    matches!(
        error.get(ContextKind::InvalidValue),
        Some(ContextValue::String(value)) if value.is_empty()
    )
}

/// Returns the bound of a `--limit` that `error` refused because its value
/// is above the bound of a page, or `None`.
fn limit_above(error: &clap::Error) -> Option<usize> {
    std::error::Error::source(error)
        .and_then(|source| source.downcast_ref::<LimitAbove>())
        .map(|above| above.most)
}

/// Returns the message of a conflict: the argument used more than once, or
/// the two arguments that cannot be used together.
fn conflict(error: &clap::Error, commands: &[&Command]) -> String {
    let invalid = error.get(ContextKind::InvalidArg);
    let prior = error.get(ContextKind::PriorArg);
    let repeated = matches!((invalid, prior), (Some(a), Some(b)) if a.to_string() == b.to_string());
    match (
        declared(invalid, commands),
        declared(prior, commands),
        repeated,
    ) {
        (Some(arg), _, true) => format!("`{}` cannot be used more than once", name(arg)),
        (_, _, true) => "an argument cannot be used more than once".to_owned(),
        (Some(arg), Some(other), false) => {
            format!("`{}` cannot be used with `{}`", name(arg), name(other))
        }
        _ => "the command line holds arguments that cannot be used together".to_owned(),
    }
}

/// Returns the message of missing required arguments, which names each
/// visible missing argument that the path declares.
fn missing(error: &clap::Error, commands: &[&Command]) -> String {
    let names: Vec<String> = match error.get(ContextKind::InvalidArg) {
        Some(ContextValue::Strings(texts)) => texts
            .iter()
            .filter_map(|text| find(text, commands))
            .map(|arg| format!("`{}`", name(arg)))
            .collect(),
        Some(ContextValue::String(text)) => find(text, commands)
            .map(|arg| format!("`{}`", name(arg)))
            .into_iter()
            .collect(),
        _ => Vec::new(),
    };
    if names.is_empty() {
        "the command needs arguments that were not given".to_owned()
    } else {
        format!(
            "the command needs arguments that were not given: {}",
            names.join(", ")
        )
    }
}
