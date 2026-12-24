//! Checks the words of one command line against a tool's command tree.

use std::iter::Peekable;

use crate::tool_skill::tree::{Argument, Command, CommandPath, Tree};

#[cfg(test)]
mod tests;

/// The flags that clap gives every command, which `commands list` leaves
/// out of its rows.
//
// RUST-10: clap gives `-V` and `--version` only to a command that declares
// a version, and the rows do not say which commands do, so the check
// accepts them on every command. A `version` field on the row replaces this.
const BUILT_IN: [&str; 4] = ["-h", "--help", "-V", "--version"];

/// The word that runs clap's `help` subcommand, which `commands list` leaves
/// out of its rows.
pub(super) const HELP: &str = "help";

/// A group of a dispatcher whose command lines the check passes unchecked,
/// which `--skip-group` names, such as `board call lint` for the group
/// `lint` of `board call`. A tool lists a plugin's commands only while the
/// plugin is on, so a skill can name commands of a plugin that is off
/// where the check runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SkipGroup {
    /// The path of the dispatcher, such as `board call`.
    dispatcher: CommandPath,
    /// The group, such as `lint`.
    group: String,
}

impl SkipGroup {
    /// Returns the group `group` of the dispatcher whose command line is
    /// `dispatcher`.
    #[cfg(test)]
    pub(crate) fn new(dispatcher: &str, group: &str) -> Self {
        Self {
            dispatcher: CommandPath::parse(dispatcher).unwrap(),
            group: group.to_owned(),
        }
    }

    /// Reads `value`, the dispatcher's command line followed by the group,
    /// such as `board call lint`.
    ///
    /// # Errors
    ///
    /// Returns the reason when `value` holds fewer than two words.
    pub(crate) fn parse(value: &str) -> Result<Self, String> {
        let words: Vec<&str> = value.split_whitespace().collect();
        let parts = words.split_last().and_then(|(group, dispatcher)| {
            Some((group, CommandPath::from_words(dispatcher.iter().copied())?))
        });
        match parts {
            Some((group, dispatcher)) => Ok(Self {
                dispatcher,
                group: (*group).to_owned(),
            }),
            _ => Err(format!(
                "`{value}` needs a dispatcher's command line and a group, such as `board call lint`"
            )),
        }
    }
}

/// What the check knows about dispatchers besides the tree.
#[derive(Debug, Default)]
pub(crate) struct Dispatch {
    /// The paths of the dispatchers that `--short-form` names. A
    /// dispatcher that lists no command, as a tool lists it where no plugin
    /// is on, is one only when the check names it.
    pub(crate) named: Vec<CommandPath>,
    /// The groups whose command lines pass unchecked.
    pub(crate) skipped: Vec<SkipGroup>,
}

impl Dispatch {
    /// Reports whether `group` of the dispatcher at `path` is skipped.
    fn skips(&self, path: &CommandPath, group: &str) -> bool {
        self.skipped
            .iter()
            .any(|skip| skip.dispatcher == *path && skip.group == group)
    }

    /// Reports whether the check names the command at `path` as a
    /// dispatcher, through `--short-form` or `--skip-group`.
    fn names(&self, path: &CommandPath) -> bool {
        self.named.iter().any(|named| named == path)
            || self.skipped.iter().any(|skip| skip.dispatcher == *path)
    }
}

/// How a command line that does not fail passes.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Pass {
    /// The words match the tree.
    Matched,
    /// The line runs a command of a skipped group, so it is not checked.
    Skipped,
}

/// Checks `words`, a command line whose first word is the name of `tree`'s
/// root, against `tree`, and returns the reason that it fails.
///
/// The words walk down the tree. A word that names a subcommand moves to it,
/// a flag must be one that the current command or a command above it
/// declares as global, a flag that takes a value must have one unless its
/// row says the value is optional, a value must
/// be one of the argument's possible values when it lists them, and every
/// other word fills the next positional argument. A placeholder such as
/// `NAME` or `<name>` counts as any value, and help notation such as
/// `[OPTIONS]`, `[--limit N]` and `ID...` is read as the words it stands
/// for. `--` ends the check, because the words after it are the tool's to
/// pass on.
///
/// A missing required argument passes, because a skill names a command in
/// prose, such as `shelf books show`, without its arguments.
///
/// # Errors
///
/// Returns the reason for the first word that fails, such as ``"`lists` is
/// not a command of `shelf books`"``.
///
/// A word such as `lint.run` below a dispatcher names a command of the
/// group `lint`. When the dispatcher lists no command of that group, the
/// reason says that the group is off where the list was read, or removed.
/// When `dispatch` skips the group, the line passes as
/// [`Pass::Skipped`].
//
// RUST-10: the check reads what a `commands list` row says, and a row does
// not say which clap action or value count an argument has. So the check
// misses the rules that clap applies across arguments, such as conflicts
// and groups that need one member, and a flag repeated when clap allows it
// once. A flag whose value is optional takes the next word as its value
// when the word does not start with `-`, as clap does, so the check misses
// a flag set with `require_equals`, which never takes the next word, and a
// tool built with crumbkit before the row's `value_optional` field still
// needs a value for such a flag. It splits the value of every
// argument that accepts many at commas, which is crumbkit's convention but
// wrong for an `ArgAction::Append` flag without a value delimiter, and it
// takes one word per value name, so `--tags a b` for a flag with
// `num_args(1..)` fails on `b`. A command alias is no subcommand to it
// either, because the rows do not list aliases. A row that gives the
// action, the value count and the aliases replaces this.
pub(crate) fn verify(tree: &Tree, words: &[String], dispatch: &Dispatch) -> Result<Pass, String> {
    let mut walk = Walk {
        tree,
        dispatch,
        command: tree.root(),
        globals: Vec::new(),
        positional: 0,
    };
    let mut rest = words.iter().skip(1).map(String::as_str).peekable();
    while let Some(word) = rest.next() {
        if word == "--" {
            return Ok(Pass::Matched);
        }
        let Some(word) = notation(word) else {
            continue;
        };
        if BUILT_IN.contains(&word) {
            continue;
        }
        if let Some(long) = word.strip_prefix("--") {
            let (name, inline) = long.split_once('=').map_or((word, None), |(name, value)| {
                (&word[..name.len() + 2], Some(value))
            });
            let argument = walk.flag(name)?;
            match (argument.value_names.len(), inline) {
                (0, None) => {}
                (0, Some(_)) => return Err(format!("`{name}` takes no value")),
                (_, Some(value)) => value_of(argument, name, value)?,
                (_, None) if argument.value_optional => {
                    if let Some(value) = optional_value(&mut rest) {
                        value_of(argument, name, value)?;
                    }
                }
                (count, None) => {
                    for _ in 0..count {
                        let value = next_value(&mut rest).ok_or_else(|| needs(name))?;
                        value_of(argument, name, value)?;
                    }
                }
            }
        } else if word.len() > 1 && word.starts_with('-') && !is_number(word) {
            walk.shorts(&word[1..], &mut rest)?;
        } else {
            match walk.word(word)? {
                Next::Word => {}
                Next::Stop => return Ok(Pass::Matched),
                Next::Skip => return Ok(Pass::Skipped),
            }
        }
    }
    Ok(Pass::Matched)
}

/// What the check does after a word that is no flag.
#[derive(Debug, PartialEq, Eq)]
enum Next {
    /// The check goes on to the next word.
    Word,
    /// The rest of the line is not checked.
    Stop,
    /// The line runs a command of a skipped group, so it is not checked.
    Skip,
}

/// The place that a command line has reached in the tree.
struct Walk<'tree> {
    /// The tree.
    tree: &'tree Tree,
    /// What the check knows about dispatchers besides the tree.
    dispatch: &'tree Dispatch,
    /// The command that the words have reached.
    command: &'tree Command,
    /// The global arguments of the commands above `command`.
    globals: Vec<&'tree Argument>,
    /// The index of the positional argument that the next value fills.
    positional: usize,
}

impl<'tree> Walk<'tree> {
    /// Returns the flag called `name` that the command accepts: its own, or
    /// a global argument of a command above it.
    fn flag(&self, name: &str) -> Result<&'tree Argument, String> {
        self.command
            .arguments
            .iter()
            .chain(self.globals.iter().copied())
            .find(|argument| argument.is_called(name))
            .ok_or_else(|| format!("`{}` has no flag `{name}`", self.command.path))
    }

    /// Checks `letters`, the letters of a word such as `-qn5` after its
    /// dash, as short flags. A flag that takes a value takes the rest of the
    /// word, or the next word when the rest is empty.
    fn shorts<'w, I: Iterator<Item = &'w str>>(
        &self,
        letters: &'w str,
        rest: &mut Peekable<I>,
    ) -> Result<(), String> {
        for (index, letter) in letters.char_indices() {
            let name = format!("-{letter}");
            let argument = self.flag(&name)?;
            if argument.value_names.is_empty() {
                continue;
            }
            let after = &letters[index + letter.len_utf8()..];
            let value = if !after.is_empty() {
                after
            } else if argument.value_optional {
                match optional_value(rest) {
                    Some(value) => value,
                    None => return Ok(()),
                }
            } else {
                next_value(rest).ok_or_else(|| needs(&name))?
            };
            return value_of(argument, &name, value);
        }
        Ok(())
    }

    /// Checks `word`, which is no flag: a subcommand to move to, or a value
    /// for the next positional argument.
    fn word(&mut self, word: &str) -> Result<Next, String> {
        let path = &self.command.path;
        let groups = self.tree.has_subcommands(path);
        let child = path.child(word);
        if let Some((group, name)) = capability(word)
            && (self.tree.is_dispatcher(path) || self.dispatch.names(path))
        {
            if self.dispatch.skips(path, group) {
                return Ok(Next::Skip);
            }
            if !self.tree.has_group(path, group) {
                return Err(format!(
                    "`{path}` lists no command in group `{group}` where its list was read, so that group is off there or removed"
                ));
            }
            if is_placeholder(name) {
                // A placeholder in place of the name stands for any command
                // of the group, so the rest of the line is not checked.
                return Ok(Next::Stop);
            }
            if self.tree.command(&child).is_none() {
                return Err(format!("`{word}` is not a command of `{path}`"));
            }
        }
        if groups && let Some(command) = self.tree.command(&child) {
            self.globals.extend(
                self.command
                    .arguments
                    .iter()
                    .filter(|argument| argument.global),
            );
            self.command = command;
            self.positional = 0;
            return Ok(Next::Word);
        }
        let Some(argument) = self.command.positionals().nth(self.positional) else {
            return if groups && (word == HELP || is_placeholder(word)) {
                // clap's `help` subcommand names any command below it, and a
                // placeholder in place of a subcommand stands for any of
                // them, so the rest of the line is not checked.
                Ok(Next::Stop)
            } else if groups {
                Err(format!("`{word}` is not a command of `{path}`"))
            } else {
                Err(format!("`{path}` takes no argument `{word}`"))
            };
        };
        if !argument.many {
            self.positional += 1;
        }
        value_of(argument, argument.name(), word).map(|()| Next::Word)
    }
}

/// Returns the group and the name of `word` when it names a command of a
/// dispatcher, as `lint.run` names `run` in the group `lint`: a group of
/// ASCII letters, digits, `_` and `-` that starts with a letter, a dot, and
/// a name with no `/`. A path such as `./books.sh` names none.
pub(super) fn capability(word: &str) -> Option<(&str, &str)> {
    let (group, name) = word.split_once('.')?;
    let plain = group.starts_with(|c: char| c.is_ascii_alphabetic())
        && group
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    (plain && !name.is_empty() && !name.contains('/')).then_some((group, name))
}

/// Returns the next word as a flag's value, or `None` when the line ends,
/// the next word is `--`, or the next word is a long flag.
fn next_value<'w>(rest: &mut impl Iterator<Item = &'w str>) -> Option<&'w str> {
    rest.next()
        .and_then(notation)
        .filter(|word| *word != "--" && !word.starts_with("--"))
}

/// Returns the next word as the value of a flag whose value is optional, and
/// takes it, when it does not start with `-`. clap reads a word that starts
/// with `-` as the next flag or `--`, so the flag then has no value.
fn optional_value<'w, I: Iterator<Item = &'w str>>(rest: &mut Peekable<I>) -> Option<&'w str> {
    rest.next_if(|word| !word.starts_with('-'))
        .and_then(notation)
}

/// Checks that `value` is one of the possible values of `argument`, called
/// `name`, when it lists them. A placeholder passes, and so does each part
/// between commas of a value for an argument that accepts many.
fn value_of(argument: &Argument, name: &str, value: &str) -> Result<(), String> {
    let possible = &argument.possible_values;
    if possible.is_empty() || is_placeholder(value) {
        return Ok(());
    }
    let parts: Vec<&str> = if argument.many {
        value.split(',').collect()
    } else {
        vec![value]
    };
    match parts
        .iter()
        .find(|part| !possible.iter().any(|p| p == *part))
    {
        None => Ok(()),
        Some(part) => Err(format!(
            "`{name}` takes one of {}, not `{part}`",
            possible.join(", ")
        )),
    }
}

/// Returns the reason that a flag called `name` has no value.
fn needs(name: &str) -> String {
    format!("`{name}` needs a value")
}

/// Returns the word that help notation in `word` stands for, or `None` when
/// the word is notation alone. `...` and `[OPTIONS]` stand for nothing, an
/// optional placeholder such as `[SHELF]` stands for nothing, `ID...` stands
/// for `ID`, and the brackets of `[--limit N]` are dropped.
fn notation(word: &str) -> Option<&str> {
    let word = word.strip_suffix("...").unwrap_or(word);
    if word.is_empty() {
        return None;
    }
    let inner = word.strip_prefix('[').unwrap_or(word);
    let inner = inner.strip_suffix(']').unwrap_or(inner);
    let bracketed = inner.len() + 2 == word.len();
    if bracketed && is_placeholder(inner) {
        return None;
    }
    // A bracket still at an end, as in `[--limit` before `N]`, belongs to
    // notation that spans words, so the word without it is checked.
    (!inner.is_empty()).then_some(inner)
}

/// Reports whether `word` is a placeholder that stands for a value: a word
/// in capitals such as `NAME` or `TASK_ID`, or a word in angle brackets
/// such as `<name>`.
fn is_placeholder(word: &str) -> bool {
    let angled = word.len() > 2 && word.starts_with('<') && word.ends_with('>');
    let capitals = word.starts_with(|c: char| c.is_ascii_uppercase())
        && word
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_' || c == '-');
    angled || capitals
}

/// Reports whether `word` is a negative number, such as `-5`, which is a
/// value and not a short flag.
fn is_number(word: &str) -> bool {
    let digits = &word[1..];
    digits.parse::<f64>().is_ok()
        && digits
            .bytes()
            .all(|byte| byte.is_ascii_digit() || byte == b'.')
}
