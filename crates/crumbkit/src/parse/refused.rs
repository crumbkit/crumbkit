//! `Unparsed` and `Refused`, which `try_parse_to` returns when it does not
//! return a parsed command, so a tool can print a refusal itself.

use std::ffi::{OsStr, OsString};
use std::io::Write;

use clap::error::ErrorKind;

use super::walked;
use super::withheld;
use super::{Printed, Stop};
use crate::codes::CLI_USAGE;
use crate::refusal::Refusal;
use crate::{Code, Failure as _, Recovery, Run, Sink};

#[cfg(test)]
mod tests;

/// What [`try_parse_to`](crate::try_parse_to) returns when it returns no parsed
/// command.
///
/// A tool that prints every refusal as crumbkit does calls
/// [`Unparsed::print`], which returns the [`Stop`] that
/// [`parse`](crate::parse) would have returned. A tool that chooses the
/// form of a refusal by a flag of its own matches `Unparsed::Refused` and
/// calls [`Refused::as_json`] before it prints.
#[derive(Debug)]
#[non_exhaustive]
pub enum Unparsed {
    /// crumbkit printed help, the version, a topic or the output of a
    /// picker that ended the run, and the run ends with this `Stop`, whose
    /// [`Stop::printed`] says which.
    Stopped(Stop),
    /// clap or crumbkit refused the command line, and nothing was printed.
    Refused(Refused),
}

impl Unparsed {
    /// Prints a refusal to the process's standard error, or to its
    /// standard output when the caller asked for JSON, as
    /// [`Refused::print`] does, and returns the `Stop` that ends the run.
    /// It prints in the form that the words chose, because it has no
    /// [`Refused::as_json`] call.
    /// A `Stopped` run already printed, so it returns its `Stop` and
    /// prints nothing.
    #[must_use]
    pub fn print(self) -> Stop {
        match self {
            Self::Stopped(stop) => stop,
            Self::Refused(refused) => refused.print(),
        }
    }

    /// Prints a refusal to `sink` as [`Refused::print_to`] does, and
    /// returns the `Stop` that ends the run. A `Stopped` run already
    /// printed, so it returns its `Stop` and prints nothing.
    #[must_use]
    pub fn print_to<O: Write, E: Write, R>(self, sink: &mut Sink<O, E, R>) -> Stop {
        match self {
            Self::Stopped(stop) => stop,
            Self::Refused(refused) => refused.print_to(sink),
        }
    }
}

/// A command line that [`try_parse_to`](crate::try_parse_to) refused and has not
/// printed.
///
/// It holds the refusal that [`parse`](crate::parse) would print, the
/// words that the caller typed, the words that crumbkit gave clap, and the
/// output flags as far as the walk of the typed words found them. A tool
/// that resolves its own aliases after a refusal reads the words, and a
/// tool with its own failure document prints the refusal itself from the
/// message, the code and the recovery.
///
/// A refusal prints as crumbkit's failure document on the output writer
/// when the walk found `--json`, and as text on the error writer
/// otherwise. A tool with a flag of its own that chooses the form of a
/// failure, such as `--error-format`, reads the flag with
/// [`Refused::value`] and passes the form it resolved to
/// [`Refused::as_json`] before it prints.
///
/// Printing consumes the refusal, so a run prints it at most once:
///
/// ```compile_fail
/// fn twice(refused: crumbkit::Refused) {
///     let _first = refused.print();
///     let _second = refused.print();
/// }
/// ```
///
/// The refusal sits in a `Box`, so a `Result` that holds a `Refused` stays
/// small on the path that parses.
#[derive(Debug)]
pub struct Refused {
    /// The refusal and what the run knew when crumbkit refused it.
    inner: Box<Inner>,
}

/// What a [`Refused`] holds.
#[derive(Debug)]
struct Inner {
    /// The refusal that `print` prints.
    refusal: Refusal,
    /// clap's error, or `None` when crumbkit refused a view flag after clap
    /// accepted the command line.
    error: Option<clap::Error>,
    /// The names of the subcommands from the root to the deepest command
    /// that the walk of the words reached.
    path: Vec<String>,
    /// The output flags as far as the walk of the typed words found them,
    /// with the command tree that crumbkit parsed against.
    output: Run,
    /// The words that the caller typed after the program name.
    typed: Vec<OsString>,
    /// The words after the program name that crumbkit gave clap.
    parsed: Vec<OsString>,
    /// The words that `flags` and `value` read: the words that the caller
    /// typed, without the word `help` that crumbkit answered (ADR-0136).
    caller: Vec<OsString>,
    /// The form that the tool chose with `as_json`: `Some(true)` for the
    /// JSON document, `Some(false)` for text, and `None` for the form that
    /// the words chose.
    json: Option<bool>,
    /// The `crumbkit.parse` span, in which the refusal prints, so the span
    /// records its code and exit code (ADR-0030).
    #[cfg(feature = "tracing")]
    span: tracing::Span,
}

impl Refused {
    /// Returns the refusal `refusal` of a run whose handle is `output`.
    /// `error` is clap's error, or `None` for a refused view flag, and
    /// `path` names the subcommands that the walk reached. `parsed` are
    /// the words after the program name as crumbkit gave them to clap,
    /// `typed` are the words as the caller typed them, and `caller` are
    /// the words that [`Refused::flags`] and [`Refused::value`] read. Each
    /// of `typed` and `caller` is `None` when it equals `parsed`.
    pub(crate) fn new(
        refusal: Refusal,
        error: Option<clap::Error>,
        path: Vec<String>,
        output: Run,
        parsed: Vec<OsString>,
        typed: Option<Vec<OsString>>,
        caller: Option<Vec<OsString>>,
    ) -> Self {
        let typed = typed.unwrap_or_else(|| parsed.clone());
        let caller = caller.unwrap_or_else(|| parsed.clone());
        Self {
            inner: Box::new(Inner {
                refusal,
                error,
                path,
                output,
                typed,
                parsed,
                caller,
                json: None,
                #[cfg(feature = "tracing")]
                span: tracing::Span::current(),
            }),
        }
    }

    /// Returns what the caller got wrong, on one line, as the refusal
    /// prints it, such as `unexpected argument '--srot' found; a similar
    /// argument exists: '--sort'`.
    #[must_use]
    pub fn message(&self) -> &str {
        self.inner.refusal.message()
    }

    /// Returns the code that the refusal prints, crumbkit's
    /// [`CLI_USAGE`](crate::codes::CLI_USAGE).
    #[must_use]
    pub const fn code(&self) -> Code<'static> {
        CLI_USAGE
    }

    /// Returns the exit code that the run ends with once the refusal prints: 2,
    /// unless the tool record lists another exit for a refused command line.
    ///
    /// ```
    /// use clap::{CommandFactory as _, Parser};
    /// use crumbkit::Tool;
    /// use crumbkit::{Unparsed, ViewFlags};
    ///
    /// #[derive(Parser)]
    /// #[command(name = "tool")]
    /// struct Cli {
    ///     #[command(flatten)]
    ///     view: ViewFlags,
    /// }
    ///
    /// let mut sink = crumbkit::Sink::new(Vec::new(), Vec::new());
    /// let parsed = crumbkit::try_parse_to::<Cli>(
    ///     &mut sink,
    ///     Cli::command(),
    ///     &Tool::new(),
    ///     ["tool", "--srot"],
    /// );
    /// let Err(Unparsed::Refused(refused)) = parsed else {
    ///     panic!("the command line parsed");
    /// };
    ///
    /// assert_eq!(refused.exit(), 2);
    /// ```
    #[must_use]
    pub fn exit(&self) -> u8 {
        self.inner.output.printing().exit(CLI_USAGE)
    }

    /// Returns what the caller does next, which the refusal prints after
    /// the message, such as running the `-h` of the deepest typed command
    /// that has a help flag. When no command on the typed path has a help
    /// flag, it is [`Recovery::None`] with a reason that says so.
    #[must_use]
    pub fn recovery(&self) -> Recovery {
        self.inner.refusal.recovery()
    }

    /// Returns the handle of the run, with the view flags as far as the walk
    /// of the typed words found them. Its [`Run::is_json`] says whether the
    /// caller asked for JSON.
    #[must_use]
    pub fn run(&self) -> &Run {
        &self.inner.output
    }

    /// Returns the words that the caller typed after the program name, as
    /// typed. `tool help nonsense` gives `help` and `nonsense`.
    #[must_use]
    pub fn typed(&self) -> &[OsString] {
        &self.inner.typed
    }

    /// Returns the words after the program name that crumbkit gave clap.
    /// They differ from [`Refused::typed`] when crumbkit turned the word
    /// `help` into `--help` or added a value that a picker picked. `tool help
    /// nonsense` gives `nonsense` and `--help`.
    #[must_use]
    pub fn parsed(&self) -> &[OsString] {
        &self.inner.parsed
    }

    /// Returns the real names of the subcommands from the root to the
    /// deepest command that the walk of the words reached, such as `books`
    /// and `show` for `tool books show --srot name`. The path is empty when
    /// the walk reached no subcommand. A tool that prints its own refusal
    /// names the deepest command's help from it, such as `tool books show
    /// --help`.
    #[must_use]
    pub fn path(&self) -> &[String] {
        &self.inner.path
    }

    /// Returns the clap ids of the arguments that the caller's words pass
    /// as flags, in the order typed, including the options that take
    /// values. A group of short flags such as `-qv` gives the id of each
    /// flag in it, and a name that no argument has gives nothing.
    ///
    /// The words are the ones that the caller typed, which
    /// [`Refused::typed`] returns, without the word `help` that crumbkit
    /// answered. So `tool help nonsense --format json` gives `format`, and
    /// the word `help`, which crumbkit gave clap as `--help`, gives no
    /// flag. A `--help` or `-h` that the caller typed gives clap's help id,
    /// `help`. A value that a picker added gives no flag either. The words
    /// are read as [`command_path`](crate::command_path) reads them, so
    /// the value of an option is never read as a flag (ADR-0136).
    #[must_use]
    pub fn flags(&self) -> Vec<String> {
        walked::flags(self.inner.output.command_tree(), &self.inner.caller)
    }

    /// Returns the last value that the words give the option whose clap id
    /// is `id`, or `None` when the words give it no value or `id` names no
    /// option. The option is the current command's own argument or a
    /// global argument of a command above it.
    ///
    /// The value is the word after the option's flag, or the text after
    /// the name in the flag's own word, as in `--format=json`, `-fjson` and
    /// `-f=json`. It comes back as one word, so a value that the option
    /// splits at its value delimiter comes back unsplit. The words are the
    /// ones that [`Refused::flags`] reads, read in the same way, so a value
    /// that a picker added comes back as `None` (ADR-0136). A tool that
    /// prints its own refusal reads a global option such as `--format`
    /// here to choose how to print it.
    #[must_use]
    pub fn value(&self, id: &str) -> Option<&OsStr> {
        walked::value(self.inner.output.command_tree(), &self.inner.caller, id)
    }

    /// Returns the word that the refusal names as wrong, or `None` when it
    /// names none, as for a missing argument. It is a subcommand that no
    /// command has, a value that its argument refused, an unexpected word
    /// or flag, or the view flag that crumbkit refused. clap names these
    /// through its error context, which needs clap's `error-context`
    /// feature (ADR-0003).
    #[must_use]
    pub fn culprit(&self) -> Option<&str> {
        let refusal = &self.inner.refusal;
        if let Some(word) = refusal
            .field("subcommand")
            .or_else(|| refusal.field("value"))
        {
            return Some(word);
        }
        let argument = refusal.field("argument")?;
        match self.inner.error.as_ref().map(clap::Error::kind) {
            None | Some(ErrorKind::UnknownArgument) => Some(argument),
            Some(ErrorKind::MissingRequiredArgument | ErrorKind::MissingSubcommand) => None,
            Some(_) => argument.starts_with('-').then_some(argument),
        }
    }

    /// Returns clap's error for the refused command line, or `None` for a
    /// refused view flag, which crumbkit refuses itself after clap accepted
    /// the line. A tool that builds its own sentence from the error's kind
    /// and context, such as the argument that conflicted or was repeated,
    /// reads `kind()` and `get(ContextKind)` here instead of parsing the
    /// line again. clap fills that context through its `error-context`
    /// feature, which crumbkit enables (ADR-0003).
    #[must_use]
    pub fn error(&self) -> Option<&clap::Error> {
        self.inner.error.as_ref()
    }

    /// Returns the refusal fixed to print in the form that `json` names,
    /// whatever the words said. With `true`, it prints one
    /// `<tool>/failure/v1` document on the output writer. With `false`, it
    /// prints text on the error writer. Without this call, it prints in the
    /// form that the walk of the words chose, which
    /// [`Run::is_json`] of [`Refused::run`] reports.
    ///
    /// A tool whose own flag chooses the form of a failure, such as
    /// `--error-format text`, reads the flag with [`Refused::value`] and
    /// passes the form it resolved here, so `tool --error-format text list
    /// --nosuch --json` prints text on standard error. The call changes
    /// neither [`Refused::run`], which still reports the words, nor the
    /// exit code and the observers' events. The [`Stop`] that printing
    /// returns holds a [`Run`] whose `is_json` reports the form that
    /// printed.
    #[must_use]
    pub fn as_json(mut self, json: bool) -> Self {
        self.inner.json = Some(json);
        self
    }

    /// Returns the refusal fixed to print none of the words that the caller
    /// typed, for a tool whose callers can type a secret, such as an email
    /// address or a token, where a flag, a value or a subcommand belongs
    /// (ADR-0266).
    ///
    /// The refusal prints a fixed sentence for clap's kind of error in place
    /// of clap's message, such as ``the value of `--role` is not one that it
    /// takes`` for an invalid value. The sentence names a flag, an argument
    /// or a subcommand only when a command on the walked path declares it
    /// and does not hide it, so a flag that clap suggests for a mistyped one
    /// is still named. The fields `argument`, `value` and `subcommand` are
    /// left out of the failure document, and [`Refused::culprit`] returns
    /// `None`. The code, the exit code, the usage lines and the recovery
    /// stay as they are, except the recovery of a `--limit` above its
    /// bound, which would run the caller's words with `--all`. That
    /// refusal offers the `-h` call of its command in place of those
    /// calls. A call that the tool's own refusal functions return stays as
    /// the tool built it.
    ///
    /// [`Refused::typed`], [`Refused::parsed`], [`Refused::flags`],
    /// [`Refused::value`] and [`Refused::error`] still return what the
    /// caller typed, because they are for the tool and print nothing.
    ///
    /// ```
    /// use clap::{Arg, Command};
    /// use crumbkit::{Tool, Unparsed};
    ///
    /// let command = Command::new("tool").arg(Arg::new("sort").long("sort"));
    /// let mut sink = crumbkit::Sink::new(Vec::new(), Vec::new());
    /// let parsed = crumbkit::try_parse_to::<()>(
    ///     &mut sink,
    ///     command,
    ///     &Tool::new(),
    ///     ["tool", "--zqxv@example.org"],
    /// );
    /// let Err(Unparsed::Refused(refused)) = parsed else {
    ///     panic!("the command line parsed");
    /// };
    ///
    /// assert_eq!(
    ///     refused.withhold_typed().message(),
    ///     "a word is not one that `tool` takes",
    /// );
    /// ```
    #[must_use]
    pub fn withhold_typed(mut self) -> Self {
        let inner = &mut *self.inner;
        let command = inner.output.command_tree();
        let message = match &inner.error {
            Some(error) => withheld::message(command, &inner.path, error),
            None => withheld::view_message(&inner.refusal),
        };
        inner.refusal.withhold(message, command, &inner.path);
        self
    }

    /// Prints the refusal to the process's standard error, or to its
    /// standard output when the caller asked for JSON, as
    /// [`parse`](crate::parse) prints it, and returns the `Stop` that ends
    /// the run. After [`Refused::as_json`], it prints in the form that the
    /// tool chose.
    ///
    /// The text form carries clap's styles on standard error as `parse`
    /// prints it: when `CLICOLOR_FORCE` is set, or when standard error is a
    /// terminal whose `TERM` is not `dumb` and `CLICOLOR` is not `0`. It is
    /// never styled under `NO_COLOR`, with the command's `ColorChoice` set
    /// to `Never`, with terminal detection off or without crumbkit's
    /// `color` feature (ADR-0131, ADR-0133).
    #[must_use]
    pub fn print(self) -> Stop {
        let (choice, detection) = self.inner.output.refusal_colour();
        self.print_to(&mut Sink::standard_for_refusal(choice, detection))
    }

    /// Prints the refusal to `sink` as [`parse_to`](crate::parse_to)
    /// prints it, and returns the `Stop` that ends the run. After
    /// [`Refused::as_json`], it prints in the form that the tool chose, and
    /// the `Stop`'s [`Run::is_json`] reports that form. The text form
    /// carries clap's styles when the sink's error writer wants them
    /// ([`Sink::styled_errors`]) and crumbkit's `color` feature is on, and
    /// is plain otherwise (ADR-0131).
    ///
    /// The run's observers hear of the refusal when it prints, and not
    /// when `try_parse_to` returns it, so a run that prints no refusal reports
    /// none.
    #[must_use]
    pub fn print_to<O: Write, E: Write, R>(self, sink: &mut Sink<O, E, R>) -> Stop {
        let Inner {
            refusal,
            error,
            path,
            mut output,
            caller,
            json,
            #[cfg(feature = "tracing")]
            span,
            ..
        } = *self.inner;
        #[cfg(feature = "tracing")]
        let _entered = span.enter();
        if let Some(json) = json {
            output.set_view(super::stop::view(json));
        }
        let number = output.printing().exit(CLI_USAGE);
        match &error {
            Some(error) => crate::events::refused(output.command_tree(), &path, error, number),
            None => crate::events::exited(number),
        }
        let code = output.print_parse_refusal(sink, &refusal);
        #[cfg(feature = "tracing")]
        crate::trace::spans::exited(&span, code);
        Stop::with_output(Printed::Refusal, code, output, path, caller)
    }
}
