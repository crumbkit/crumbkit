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
                Self { words, root: node }
            }
            None => Self {
                words,
                root: command,
            },
        }
    }

    /// Returns the words that name the tool's command in `text`, such as
    /// `tool books`, at the first place where the tool's words are followed
    /// by the name or an alias of a visible subcommand of its root. It
    /// splits `text` on white space and drops the backticks, quotes and
    /// punctuation around each word, so "`tool books list`" and "run tool
    /// books" both match, and "run tool again" does not.
    fn find(&self, text: &str) -> Option<String> {
        let words: Vec<&str> = text.split_whitespace().map(bare).collect();
        let size = self.words.len();
        words.windows(size + 1).find_map(|window| {
            let (tool, next) = window.split_at(size);
            let word = next.first()?;
            (tool == self.words.as_slice() && self.names_subcommand(word)).then(|| window.join(" "))
        })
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
