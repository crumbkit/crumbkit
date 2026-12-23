//! The rule `recoveries/message-value`, which finds a failure whose message
//! holds a value that the caller gave, or a path, that no field carries. An
//! agent that reads the failure's JSON then has to take the value out of
//! English text (KIT-3).

use clap::{Arg, Command};
use crumbkit::FieldValue;

use super::chain::Walk;
use crate::ReadFailure;
use crate::allow::{self, Rule};

impl Walk<'_> {
    /// Adds a problem for each value that the caller gave on the command
    /// line `words`, below the tool's name, and each path that the message
    /// of `failure` holds and no field of it carries, when the failure,
    /// which the run `label` of the command at `path` printed for the chain
    /// `start`, has one of the tool's declared codes. It adds one problem
    /// when the failure has no message. An opt-out from
    /// `recoveries/message-value` that covers the command excuses them. A
    /// failure with a code that crumbkit owns is not read, because a tool
    /// cannot change its text.
    pub(super) fn message_values(
        &mut self,
        start: &str,
        label: &str,
        path: &str,
        words: &[String],
        failure: &ReadFailure,
    ) {
        let code = failure.code();
        if !self.declared.iter().any(|declared| declared == code) {
            return;
        }
        let excuse = format!(
            "an opt-out from `{}` names `{}` with a reason",
            Rule::MessageValue.id(),
            allow::command_line(self.command, path)
        );
        let Some(message) = failure.message() else {
            if !self.allowances.excuses(Rule::MessageValue, path) {
                self.problems.push(format!(
                    "{start}: {label} fails with {code}, and the check cannot read its message, so it cannot tell whether the message holds a value that no field carries. A failure reader passes the message with ReadFailure::with_message, or {excuse}"
                ));
            }
            return;
        };
        let found = unfielded(
            message,
            failure.fields(),
            &caller_values(self.command, words),
        );
        if found.is_empty() || self.allowances.excuses(Rule::MessageValue, path) {
            return;
        }
        for what in found {
            self.problems.push(format!(
                "{start}: {label} fails with {code}, whose message \"{message}\" holds {what}, which no field carries, so an agent must read it out of the text. Failure::fields, or field(name = ..) in #[derive(Failure)], can carry it, or {excuse}"
            ));
        }
    }
}

/// Returns each value in `message` that no field of `fields` carries, as a
/// phrase such as "the value `emma`" or "the path `/srv/books.toml`": first
/// each of `given`, the values the caller gave, then each path. It first
/// takes out of the message each whole-word appearance of a text or a
/// number that a field holds, so a field's path that holds spaces, or a
/// `file` and a `line` field beside `books.toml:12`, passes.
fn unfielded(message: &str, fields: &[(String, FieldValue<'_>)], given: &[String]) -> Vec<String> {
    let mut held = Vec::new();
    for (_, value) in fields {
        scalars(value, &mut held);
    }
    // A longer value goes first, so a path is taken out before a part of it.
    held.sort_by_key(|text| std::cmp::Reverse(text.len()));
    let mut rest = message.to_owned();
    for text in &held {
        rest = without(&rest, text);
    }
    // Each value is named once, as the caller's value when the caller gave
    // it, so a path that the caller gave is not also named as a path.
    let mut named: Vec<&str> = Vec::new();
    let mut found = Vec::new();
    for value in given {
        if !named.contains(&value.as_str()) && !spans(&rest, value).is_empty() {
            named.push(value);
            found.push(format!("the value `{value}`"));
        }
    }
    for word in rest
        .split_whitespace()
        .map(bare)
        .map(without_location)
        .filter(|word| is_path(word))
    {
        if !named.contains(&word) {
            named.push(word);
            found.push(format!("the path `{word}`"));
        }
    }
    found
}

/// Adds the text of each text, number and boolean that `value` holds, at
/// any depth of lists and objects, to `held`.
fn scalars(value: &FieldValue<'_>, held: &mut Vec<String>) {
    match value {
        FieldValue::Text(text) if !text.is_empty() => held.push(text.to_string()),
        FieldValue::Integer(number) => held.push(number.to_string()),
        FieldValue::Unsigned(number) => held.push(number.to_string()),
        FieldValue::Boolean(boolean) => held.push(boolean.to_string()),
        FieldValue::List(items) => items.iter().for_each(|item| scalars(item, held)),
        FieldValue::Object(entries) => entries.iter().for_each(|(_, item)| scalars(item, held)),
        _ => {}
    }
}

/// Reports whether `c` continues a word: a letter, a digit, `_`, `-` or a
/// path separator. A path separator does not end a word, so `a` is no whole
/// word of `/srv/a.toml`.
fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '-' | '/' | '\\')
}

/// Returns the start of each whole-word appearance of `value` in `text`:
/// one that no word character comes directly before or after. A full stop
/// counts as a word character only when a letter or a digit follows it on
/// the far side, so `7` is a whole word of "no book 7." and not of `7.5`.
fn spans(text: &str, value: &str) -> Vec<usize> {
    if value.is_empty() {
        return Vec::new();
    }
    text.match_indices(value)
        .filter(|&(at, _)| {
            let mut before = text[..at].chars().rev();
            let mut after = text[at + value.len()..].chars();
            !continues(before.next(), before.next()) && !continues(after.next(), after.next())
        })
        .map(|(at, _)| at)
        .collect()
}

/// Reports whether `next`, the character beside a value, with `far`, the
/// one beyond it, continue the value's word.
fn continues(next: Option<char>, far: Option<char>) -> bool {
    match next {
        Some('.') => far.is_some_and(char::is_alphanumeric),
        Some(c) => is_word_char(c),
        None => false,
    }
}

/// Returns `text` with each whole-word appearance of `value` replaced by a
/// space.
fn without(text: &str, value: &str) -> String {
    let mut rest = String::with_capacity(text.len());
    let mut from = 0;
    for at in spans(text, value) {
        if at < from {
            continue;
        }
        rest.push_str(&text[from..at]);
        rest.push(' ');
        from = at + value.len();
    }
    rest.push_str(&text[from..]);
    rest
}

/// Returns `word` without the quotes, brackets and punctuation around it,
/// and without a full stop or a colon at its end.
fn bare(word: &str) -> &str {
    let quote = |c: char| {
        matches!(
            c,
            '`' | '"' | '\'' | '(' | ')' | '[' | ']' | '{' | '}' | '<' | '>'
        )
    };
    word.trim_matches(|c: char| quote(c) || matches!(c, ',' | ';' | '!' | '?'))
        .trim_end_matches(['.', ':'])
}

/// Returns `word` without a line number, or a line and a column, at its
/// end, such as `data/books.toml` for `data/books.toml:12` and
/// `/srv/books.toml` for `/srv/books.toml:12:5`, so that the path test reads
/// the file's extension and the finding names the path alone.
fn without_location(word: &str) -> &str {
    let mut word = word;
    for _ in 0..2 {
        match word.rsplit_once(':') {
            Some((head, digits))
                if !head.is_empty()
                    && !digits.is_empty()
                    && digits.bytes().all(|byte| byte.is_ascii_digit()) =>
            {
                word = head;
            }
            _ => break,
        }
    }
    word
}

/// Reports whether `word` is a path: it starts with `/`, `./`, `../` or
/// `~/` (on Windows also `.\` or a drive such as `C:\`), or it holds a
/// separator and its last part has a file extension, such as
/// `data/books.toml`. A URL is no path, and neither are `and/or` and
/// `application/json`, whose last parts have no extension.
fn is_path(word: &str) -> bool {
    if word.contains("://") || word.len() < 2 {
        return false;
    }
    if ["/", "./", "../", "~/"]
        .iter()
        .any(|start| word.starts_with(start))
    {
        return true;
    }
    let separators: &[char] = if cfg!(windows) { &['/', '\\'] } else { &['/'] };
    if cfg!(windows) && (word.starts_with(".\\") || is_drive(word)) {
        return true;
    }
    let Some((_, last)) = word.rsplit_once(separators) else {
        return false;
    };
    last.rsplit_once('.').is_some_and(|(stem, extension)| {
        !stem.is_empty()
            && extension.len() <= 10
            && extension.starts_with(|c: char| c.is_ascii_alphabetic())
            && extension.chars().all(|c| c.is_ascii_alphanumeric())
    })
}

/// Reports whether `word` starts with a drive, such as `C:\` or `C:/`.
fn is_drive(word: &str) -> bool {
    let mut chars = word.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.next() == Some(':')
        && matches!(chars.next(), Some('/' | '\\'))
}

/// Returns each value that the caller gave on the command line `words`,
/// below the tool's name, in order: every word after the command path that
/// is not a flag's name, and the value of each flag. A value of an argument
/// with a fixed set of values, such as `--format json`, is left out,
/// because the tool names it and no agent need read it back.
fn caller_values(root: &Command, words: &[String]) -> Vec<String> {
    let mut node = root;
    let mut values = Vec::new();
    let mut positional = false;
    let mut only_values = false;
    let mut words = words.iter();
    while let Some(word) = words.next() {
        if !only_values && word == "--" {
            only_values = true;
            continue;
        }
        if !only_values && word.len() > 1 && word.starts_with('-') {
            let (name, inline) = match word.split_once('=') {
                Some((name, value)) => (name, Some(value)),
                None => (word.as_str(), None),
            };
            let arg = flag(node, name);
            let takes = arg.is_none_or(|arg| arg.get_action().takes_values());
            let value = match inline {
                Some(value) => Some(value.to_owned()),
                None if arg.is_some() && takes => words.next().cloned(),
                None => None,
            };
            if let Some(value) = value
                && !arg.is_some_and(is_fixed)
            {
                values.push(value);
            }
            continue;
        }
        if !positional
            && !only_values
            && let Some(sub) = node.find_subcommand(word)
        {
            node = sub;
            continue;
        }
        positional = true;
        let fixed = node
            .get_positionals()
            .filter(|arg| is_fixed(arg))
            .any(|arg| {
                arg.get_possible_values()
                    .iter()
                    .any(|value| value.matches(word, false))
            });
        if !fixed {
            values.push(word.clone());
        }
    }
    values
}

/// Returns the argument of `node` that the flag `name`, such as `--author`
/// or `-a`, names.
fn flag<'c>(node: &'c Command, name: &str) -> Option<&'c Arg> {
    if let Some(long) = name.strip_prefix("--") {
        return node.get_arguments().find(|arg| {
            arg.get_long() == Some(long)
                || arg
                    .get_all_aliases()
                    .is_some_and(|aliases| aliases.contains(&long))
        });
    }
    let short = name.strip_prefix('-')?.chars().next()?;
    node.get_arguments()
        .find(|arg| arg.get_short() == Some(short))
}

/// Reports whether `arg` takes one of a fixed set of values.
fn is_fixed(arg: &Arg) -> bool {
    !arg.get_possible_values().is_empty()
}

#[cfg(test)]
mod tests;
