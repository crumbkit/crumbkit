//! A failure's recovery ready to print, with a `Recovery::Run` or
//! `Recovery::Terminal` call rendered as text, and a `Recovery::Program` command line quoted.

use std::borrow::Cow;

use clap::Command;
use serde::Serialize;
use serde::ser::{SerializeMap, Serializer};

use super::UNAVAILABLE;
use crate::help::quote;
use crate::printable::holds_escaped;
use crate::{CallArg, CallTarget, FieldValue, Recovery, Then};

/// A [`Recovery`] ready to print: a `Recovery::Run` or `Recovery::Terminal`
/// call is rendered against the tool's command, and a call that cannot be rendered becomes `None` with
/// crumbkit's reason.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum RecoveryStep {
    /// Run this command line, such as `shelf books list`.
    Run(String),
    /// Run this command line once with every value of the failure's list
    /// field `field` in place of the argument's placeholder, such as
    /// `shelf books show <ID>...` with every value of `left_out`. A call
    /// built with `Call::all` or `Call::typed_all` renders as this step.
    RunAll {
        /// The command line, with the argument's placeholder in place of the
        /// values.
        call: String,
        /// The name of the failure's field whose values the call takes.
        field: String,
    },
    /// A person must run this command line in a terminal.
    Terminal(String),
    /// Run this command of another program.
    Program {
        /// The word that runs the program.
        program: String,
        /// The arguments, as the caller types them.
        args: Vec<String>,
        /// The command line, quoted for a shell.
        run: String,
    },
    /// Run the same command again later.
    Retry,
    /// Make this repair, then take the step `then`, which is a `Run`,
    /// `RunAll`, `Terminal` or `Retry` step.
    After {
        /// What the caller repairs first.
        repair: String,
        /// The step that follows the repair.
        then: Box<RecoveryStep>,
    },
    /// Follow this advice.
    Hint(String),
    /// There is no next step, for this reason.
    None(String),
}

impl RecoveryStep {
    /// Reads `recovery` into a step, rendering a `Recovery::Run` or
    /// `Recovery::Terminal` call against `command`. It returns `Err` with a
    /// `RecoveryStep::None` when the recovery offers no step: a
    /// `Recovery::None`, a call that cannot be rendered because it does not
    /// resolve, a `Recovery::Terminal` call that holds a placeholder, or a
    /// `Recovery::After` whose `then` is one of those. It
    /// adds the reason that such a call offers no step to `unrendered`.
    pub(super) fn offered(
        recovery: Recovery,
        command: &mut Command,
        unrendered: &mut Vec<String>,
    ) -> Result<Self, Self> {
        match recovery {
            Recovery::Run(call) => {
                let all = all_field(&call);
                Self::rendered(&call, command, unrendered).map(|call| match all {
                    Some(field) => Self::RunAll {
                        call,
                        field: field.to_owned(),
                    },
                    None => Self::Run(call),
                })
            }
            Recovery::Terminal(call) => {
                let rendered = Self::rendered(&call, command, unrendered)?;
                // `words` returns `None` for a call with a placeholder, and
                // the call has rendered, so every lookup in it succeeds.
                if crate::call::words(&call, command).is_none() {
                    unrendered.push(format!(
                        "the terminal call `{rendered}` holds a placeholder, and a terminal runs a call exactly as it prints"
                    ));
                    return Err(Self::None(UNAVAILABLE.to_owned()));
                }
                Ok(Self::Terminal(rendered))
            }
            Recovery::Program { program, args } => {
                let Some(run) = crate::step::program_line(program, &args) else {
                    unrendered.push(format!(
                        "an argument of the command `{}` holds a control character, a format character or a line or paragraph separator",
                        program.name()
                    ));
                    return Err(Self::None(UNAVAILABLE.to_owned()));
                };
                Ok(Self::Program {
                    program: program.name().to_owned(),
                    args,
                    run,
                })
            }
            Recovery::Retry => Ok(Self::Retry),
            Recovery::After { repair, then } => {
                let then = match then {
                    Then::Run(call) => Recovery::Run(call),
                    Then::Terminal(call) => Recovery::Terminal(call),
                    Then::Retry => Recovery::Retry,
                    _ => return Err(Self::None(UNAVAILABLE.to_owned())),
                };
                Self::offered(then, command, unrendered).map(|then| Self::After {
                    repair,
                    then: Box::new(then),
                })
            }
            Recovery::Hint(text) => Ok(Self::Hint(text)),
            Recovery::None { reason } => Err(Self::None(reason)),
            // A recovery that a newer crumbkit-codes added prints as
            // unavailable (ADR-0284).
            _ => Err(Self::None(UNAVAILABLE.to_owned())),
        }
    }

    /// Returns `call` rendered against `command`. A call that does not
    /// resolve adds its reason to `unrendered` and returns `Err` with the
    /// `RecoveryStep::None` that prints in its place.
    fn rendered(
        call: &crate::Call,
        command: &mut Command,
        unrendered: &mut Vec<String>,
    ) -> Result<String, Self> {
        crate::call::render(call, command).map_err(|error| {
            unrendered.push(error.to_string());
            Self::None(UNAVAILABLE.to_owned())
        })
    }

    /// Returns the text of the step's `help:` line. A `RunAll` step prints
    /// its call with the values of its field from `fields` in place of the
    /// placeholder, each quoted for a shell that would split
    /// or expand it, such as ``run `shelf books show 4 5 'Le Guin'` ``. When
    /// the field holds no value, the line names the call and the field.
    ///
    /// It returns `None` when the command line holds a character that the
    /// text escapes, because the escape would make it another command
    /// (ADR-0271), when the command line holds a backtick, and when a value
    /// of a `RunAll` step's field is an object or a list inside the list,
    /// which is no word that a caller types. JSON keeps the step in each
    /// case.
    pub(super) fn help(&self, fields: &[(String, FieldValue<'static>)]) -> Option<Cow<'_, str>> {
        let help = match self {
            Self::Run(call) => format!("run `{}`", printed(call)?),
            Self::RunAll { call, field } => {
                let values = match fields.iter().find(|(name, _)| name == field) {
                    Some((_, value)) => list_words(value)?,
                    None => Vec::new(),
                };
                match placeholder(call) {
                    Some((start, end)) if !values.is_empty() => format!(
                        "run `{}`",
                        printed(&format!(
                            "{}{}{}",
                            &call[..start],
                            values.join(" "),
                            &call[end..]
                        ))?
                    ),
                    _ => format!("run `{}` with every value of {field}", printed(call)?),
                }
            }
            Self::Terminal(call) => format!("run `{}` in a terminal", printed(call)?),
            Self::Program { run, .. } => format!("run `{}`", printed(run)?),
            Self::Retry => return Some(Cow::Borrowed("run the same command again later")),
            Self::After { repair, then } => {
                let then = match **then {
                    Self::Retry => Cow::Borrowed("run the same command again"),
                    _ => then.help(fields)?,
                };
                return Some(Cow::Owned(format!("{repair}, then {then}")));
            }
            Self::Hint(text) => return Some(Cow::Borrowed(text)),
            Self::None(reason) => return Some(Cow::Owned(no_step(reason))),
        };
        (!holds_escaped(&help)).then_some(Cow::Owned(help))
    }
}

/// Returns `command`, a command line that a `help:` line prints, or `None`
/// when it holds a backtick.
fn printed(command: &str) -> Option<&str> {
    (!command.contains('`')).then_some(command)
}

/// Returns the text of the `help:` line of a failure without a next step,
/// for `reason`.
pub(super) fn no_step(reason: &str) -> String {
    format!("no next step: {reason}")
}

/// Returns the field that a `Call::all` argument of `call`, or the place of
/// a call from `Call::typed_all`, takes its values from, or `None` when the
/// call has neither.
fn all_field(call: &crate::Call) -> Option<&'static str> {
    if let Some((_, _, field)) = call.typed_slot() {
        return Some(field);
    }
    let CallTarget::Command { args, .. } = call.target() else {
        return None;
    };
    args.iter().find_map(|arg| match arg {
        CallArg::All { field, .. } => Some(*field),
        _ => None,
    })
}

/// Returns the start and end of the first word of `call` that is a
/// placeholder, such as `<ID>...` or `<ID>`, or `None` when it has none.
///
/// The words of a rendered call are separated by spaces, and a value that
/// holds a space or a `<` sits between single quotes, so the scan skips the
/// text between quotes, and the `\'` and `\\` that `quote` writes for a quote
/// and a backslash inside a value. A call from `Call::all` holds no other
/// placeholder, which rendering enforces, and a call from `Call::typed_all`
/// quotes each of its words, so the first placeholder is the one the values
/// replace.
fn placeholder(call: &str) -> Option<(usize, usize)> {
    let mut quoted = false;
    let mut escaped = false;
    let mut start = 0;
    for (index, c) in call.char_indices().chain([(call.len(), ' ')]) {
        if escaped {
            escaped = false;
        } else if quoted {
            quoted = c != '\'';
        } else if c == '\\' {
            escaped = true;
        } else if c == '\'' {
            quoted = true;
        } else if c == ' ' {
            if is_placeholder(&call[start..index]) {
                return Some((start, index));
            }
            start = index + 1;
        }
    }
    None
}

/// Returns whether `word` is one placeholder: `<`, one or more ASCII
/// letters, digits, `_` or `-`, and `>`, with clap's `...` after it when the
/// argument takes many values.
fn is_placeholder(word: &str) -> bool {
    let word = word.strip_suffix("...").unwrap_or(word);
    word.strip_prefix('<')
        .and_then(|rest| rest.strip_suffix('>'))
        .is_some_and(|name| {
            !name.is_empty()
                && name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        })
}

/// Returns the items of a list field as words that a caller types, as
/// [`item_text`] returns each, or `None` when an item is an object or a list.
/// A value that is not a list is one word.
fn list_words(value: &FieldValue<'_>) -> Option<Vec<String>> {
    let FieldValue::List(items) = value else {
        return item_text(value).map(|word| vec![word]);
    };
    items.iter().map(item_text).collect()
}

/// Returns one value as a caller types it: text quoted for a shell, and a
/// number, a boolean or null as its JSON, which is one word that a shell
/// reads unchanged. It returns `None` for an object or a list, whose JSON is
/// no word that a caller types.
fn item_text(value: &FieldValue<'_>) -> Option<String> {
    match value {
        FieldValue::Text(text) => Some(quote(text)),
        FieldValue::Integer(number) => Some(number.to_string()),
        FieldValue::Unsigned(number) => Some(number.to_string()),
        FieldValue::Boolean(boolean) => Some(boolean.to_string()),
        FieldValue::Null => Some("null".to_owned()),
        _ => None,
    }
}

/// Serializes the step as an object tagged by `kind`, such as
/// `{"kind":"run","call":"shelf books list"}` or `{"kind":"retry"}`. A
/// `RunAll` step is a `run` step with `all`, the name of its field, such as
/// `{"kind":"run","call":"shelf books show <ID>...","all":"left_out"}`. A
/// `Terminal` step is `{"kind":"terminal","call":"shelf login"}`.
impl Serialize for RecoveryStep {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let (kind, field, all) = match self {
            Self::Run(call) => ("run", Some(("call", call)), None),
            Self::RunAll { call, field } => ("run", Some(("call", call)), Some(field)),
            Self::Terminal(call) => ("terminal", Some(("call", call)), None),
            Self::Program { program, args, run } => {
                let mut map = serializer.serialize_map(Some(4))?;
                map.serialize_entry("kind", "program")?;
                map.serialize_entry("program", program)?;
                map.serialize_entry("args", args)?;
                map.serialize_entry("run", run)?;
                return map.end();
            }
            Self::After { repair, then } => {
                let mut map = serializer.serialize_map(Some(3))?;
                map.serialize_entry("kind", "after")?;
                map.serialize_entry("repair", repair)?;
                map.serialize_entry("then", then)?;
                return map.end();
            }
            Self::Retry => ("retry", None, None),
            Self::Hint(text) => ("hint", Some(("text", text)), None),
            Self::None(reason) => ("none", Some(("reason", reason)), None),
        };
        let entries = 1 + usize::from(field.is_some()) + usize::from(all.is_some());
        let mut map = serializer.serialize_map(Some(entries))?;
        map.serialize_entry("kind", kind)?;
        if let Some((name, value)) = field {
            map.serialize_entry(name, value)?;
        }
        if let Some(all) = all {
            map.serialize_entry("all", all)?;
        }
        map.end()
    }
}
