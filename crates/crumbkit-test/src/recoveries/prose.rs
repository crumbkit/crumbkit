//! The rule `recoveries/prose-command`, which finds a failure's advice that
//! writes one of the tool's own commands as text. A typed step, such as
//! `Recovery::Run(Call)`, renders against the command tree and the check
//! runs it. The same command written in a hint is checked by nothing, and
//! an agent cannot run it without reading the prose (KIT-3).

use clap::Command;

use super::chain::Walk;
use crate::RecoveryStep;
use crate::allow::{self, Rule};
use crate::{ReadFailure, tree};

/// The words that run the tool, such as `cargo crumbkit`, and the command
/// whose visible subcommands may follow them.
pub(super) struct Invocation<'c> {
    /// The words that run the tool: the clap root's name and then the path
    /// of the help root.
    words: Vec<&'c str>,
    /// The command that the words run.
    root: &'c Command,
    /// The tool's clap root, whose options may also come before the
    /// subcommand.
    command: &'c Command,
}

impl<'c> Invocation<'c> {
    /// Returns the invocation of `command`, the tool's clap root, whose
    /// help root is `root`. A help root that names no command leaves the
    /// invocation at the clap root, as crumbkit's help does.
    pub(super) fn new(command: &'c Command, root: &'c [&'c str]) -> Self {
        let mut words = vec![command.get_name()];
        match tree::find(command, root.iter().copied()) {
            Some(node) => {
                words.extend(root.iter().copied());
                Self {
                    words,
                    root: node,
                    command,
                }
            }
            None => Self {
                words,
                root: command,
                command,
            },
        }
    }

    /// Returns the words that name the tool's command in `text`, such as
    /// `tool books` or `tool -C dir books`, at the first place where the
    /// tool's words are followed by the name or an alias of a visible
    /// subcommand of its root.
    ///
    /// It splits `text` on white space and drops the backticks, quotes and
    /// punctuation around each word, so "`tool books list`" and "run tool
    /// books" both match, and "run tool again" does not. The tool's words
    /// compare ASCII case-insensitively, so "Tool books" at the start of a
    /// sentence matches; a subcommand's name and aliases compare exactly,
    /// as clap compares them.
    ///
    /// Between the tool's words and the subcommand it skips each word that
    /// starts with `-`, and also the next word when the skipped word is an
    /// option that the help root or the clap root declares as taking a
    /// value and that does not hold its value, as `--format=json` and
    /// `-Cdir` do. An option that neither root declares is skipped alone,
    /// so "run tool --books to see more" passes.
    ///
    /// This is a deliberately small parser. It misses a command whose
    /// undeclared option takes a value, such as "tool --unknown x books",
    /// it treats `--` as one more skipped word, and it splits a quoted
    /// value with spaces into several words. Once a tool needs those, clap's
    /// own parser, run over the split words with `try_get_matches_from`,
    /// replaces this one.
    fn find(&self, text: &str) -> Option<String> {
        let words: Vec<&str> = text.split_whitespace().map(bare).collect();
        let size = self.words.len();
        (0..words.len()).find_map(|start| {
            let tool = words.get(start..start + size)?;
            let same = tool
                .iter()
                .zip(&self.words)
                .all(|(word, own)| word.eq_ignore_ascii_case(own));
            if !same {
                return None;
            }
            let at = self.skip_options(&words, start + size);
            let word = words.get(at)?;
            self.names_subcommand(word)
                .then(|| words[start..=at].join(" "))
        })
    }

    /// Returns the index of the first word at or after `at` in `words` that
    /// is neither an option nor the value of a declared option that takes
    /// one.
    fn skip_options(&self, words: &[&str], mut at: usize) -> usize {
        while let Some(word) = words.get(at) {
            if !word.starts_with('-') {
                break;
            }
            at += if self.takes_next_word(word) { 2 } else { 1 };
        }
        at
    }

    /// Reports whether `word`, which starts with `-`, is an option that the
    /// help root or the clap root declares as taking a value, written
    /// without its value, so that the next word is its value.
    fn takes_next_word(&self, word: &str) -> bool {
        let long = word.strip_prefix("--");
        let mut chars = word.chars().skip(1);
        let short = match (chars.next(), chars.next()) {
            (Some(short), None) => Some(short),
            _ => None,
        };
        let declares = |command: &Command| {
            command.get_arguments().any(|arg| {
                arg.get_action().takes_values()
                    && (long.is_some_and(|long| {
                        arg.get_long_and_visible_aliases()
                            .is_some_and(|longs| longs.contains(&long))
                    }) || short.is_some_and(|short| {
                        arg.get_short_and_visible_aliases()
                            .is_some_and(|shorts| shorts.contains(&short))
                    }))
            })
        };
        declares(self.root) || declares(self.command)
    }

    /// Reports whether `word` is the name or an alias of a visible
    /// subcommand of the root.
    fn names_subcommand(&self, word: &str) -> bool {
        self.root.get_subcommands().any(|subcommand| {
            !subcommand.is_hide_set()
                && (subcommand.get_name() == word
                    || subcommand.get_all_aliases().any(|alias| alias == word))
        })
    }
}

/// Returns `word` without the characters around it that are neither
/// letters, digits, `-` nor `_`, such as backticks, quotes and a closing
/// full stop. A leading `-` stays, so a flag such as `--books` names no
/// subcommand.
fn bare(word: &str) -> &str {
    word.trim_matches(|c: char| !(c.is_alphanumeric() || c == '-' || c == '_'))
}

/// Returns each text that `steps` print as advice, with the name of its
/// kind: the text of a `hint` step, the repair of an `after` step and the
/// reason of a `none` step.
fn advice(steps: &[RecoveryStep]) -> impl Iterator<Item = (&'static str, &str)> {
    steps.iter().filter_map(|step| match step {
        RecoveryStep::Hint(text) => Some(("hint", text.as_str())),
        RecoveryStep::After { repair, .. } => Some(("repair", repair.as_str())),
        RecoveryStep::None(reason) => Some(("reason", reason.as_str())),
        _ => None,
    })
}

impl Walk<'_> {
    /// Adds a problem for each text that `failure` prints as advice and
    /// that writes one of the tool's own commands, when the failure, which
    /// the run `label` of the command at `path` printed for the chain
    /// `start`, has one of the tool's declared codes, unless an opt-out
    /// from `recoveries/prose-command` covers the command. A failure with a
    /// code that crumbkit owns is not read, because a tool cannot change
    /// its text.
    pub(super) fn prose(&mut self, start: &str, label: &str, path: &str, failure: &ReadFailure) {
        let code = failure.code();
        if !self.declared.iter().any(|declared| declared == code) {
            return;
        }
        for (kind, text) in advice(failure.steps()) {
            let Some(named) = self.invocation.find(text) else {
                continue;
            };
            if self.allowances.excuses(Rule::ProseCommand, path) {
                continue;
            }
            self.problems.push(format!(
                "{start}: {label} fails with {code}, whose {kind} \"{text}\" writes the tool's command `{named}` as text, which an agent cannot run. Recovery::Run(Call) can run the command next, Recovery::after(repair, Then::Run(call)) can run it after a repair, or an opt-out from `{}` names `{}` with a reason",
                Rule::ProseCommand.id(),
                allow::command_line(self.command, path)
            ));
        }
    }
}
