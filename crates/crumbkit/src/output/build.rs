//! `ViewFlags`, the view flags that a tool flattens into its clap parser or
//! builds itself, and `Run::new`, which builds the handle of a run from
//! them.

use std::ffi::OsString;
use std::io::Write;

use clap::{ArgMatches, Args, Command};

use super::failure::Printing;
use super::{DryRun, Run, budget};
use crate::parse::{Printed, Stop};
use crate::view::View;
use crate::{Sink, Spelling, Tool};

/// The flags that choose how a command prints its result: `--json`,
/// `--fields`, `--long` and `--full`.
///
/// A tool adds them to its own clap parser with `#[command(flatten)]`. Every
/// flag is global, so it also works after a subcommand: `shelf books list
/// --json`. `ViewFlags` adds no description to the command that flattens
/// it, and nor does any other argument type of crumbkit, so a command
/// without a doc comment of its own has none in its help.
///
/// - `--json` prints a JSON document, on one line unless the tool record sets
///   [`JsonLayout::Pretty`](crate::JsonLayout::Pretty).
/// - `--long` adds the row type's [`Row::LONG_COLUMNS`](crate::Row::LONG_COLUMNS).
///   When the row type names [`Row::TEXT_COLUMNS`](crate::Row::TEXT_COLUMNS),
///   it also adds the rest of `Row::COLUMNS` to the text.
/// - `--full` prints every field of every row in declaration order, and needs `--json`.
/// - `--fields a,b` prints exactly the named fields in that order, and
///   conflicts with `--long` and `--full`.
///
/// [`parse`](crate::parse()) reads the four flags from clap's matches by
/// their ids, [`JSON_ID`](Self::JSON_ID), [`FIELDS_ID`](Self::FIELDS_ID),
/// [`LONG_ID`](Self::LONG_ID) and [`FULL_ID`](Self::FULL_ID), before the
/// tool's type takes the values, and puts them in the [`Run`] that it
/// returns. The tool's own copy of `ViewFlags` is then unused. The ids
/// start with `crumbkit_`, so a tool's own argument with the id `json` or
/// `long` is never read as a view flag. A tool that defines the flags in
/// its own parser gives its arguments those ids and marks them global, and
/// `parse` reads them the same way. A [`Call`](crate::Call) that names a
/// view flag names it by the same constant, as in
/// `Call::new(&["books", "list"]).arg(ViewFlags::JSON_ID)`. A tool without
/// the flags parses with every view flag off.
///
/// A tool that parses with clap alone passes the `ViewFlags` that clap
/// parsed to [`Run::new`], which refuses `--full` without `--json` and
/// `--fields` with `--long` or `--full` (ADR-0093). A tool that parses the
/// flags its own way builds them with [`ViewFlags::new`] and the builders:
///
/// ```
/// use crumbkit::ViewFlags;
///
/// let view = ViewFlags::new()
///     .json(true)
///     .fields(vec!["id".to_owned(), "title".to_owned()]);
/// ```
#[derive(Args, Clone, Debug, Default)]
// The doc comment is rustdoc, and clap would copy it into the help of a
// command without a description of its own.
#[command(about = None, long_about = None)]
pub struct ViewFlags {
    /// `--json`, which prints the result as a JSON document.
    #[arg(
        id = ViewFlags::JSON_ID,
        long = "json",
        global = true,
        help = "Print the result as a JSON document. The default prints text."
    )]
    pub(crate) json: bool,

    /// `--fields`, the names of the fields to print, in order.
    #[arg(
        id = ViewFlags::FIELDS_ID,
        long = "fields",
        global = true,
        value_name = "FIELD",
        value_delimiter = ',',
        help = ViewFlags::FIELDS_HELP
    )]
    pub(crate) fields: Vec<String>,

    /// `--long`, which adds the row type's long columns.
    #[arg(
        id = ViewFlags::LONG_ID,
        long = "long",
        global = true,
        help = ViewFlags::LONG_HELP
    )]
    pub(crate) long: bool,

    /// `--full`, which prints every field of every row with `--json`.
    #[arg(
        id = ViewFlags::FULL_ID,
        long = "full",
        global = true,
        help = "With --json, print every field of every row. The default prints only the fields of the columns."
    )]
    pub(crate) full: bool,
}

impl ViewFlags {
    /// The clap id of `--json`, `crumbkit_json`. A [`Call`](crate::Call)
    /// names the flag with it, and a tool that declares the flag by hand
    /// gives its argument this id.
    pub const JSON_ID: &'static str = "crumbkit_json";

    /// The help of `--fields`. `parse` replaces it on a leaf whose row type
    /// names text columns.
    pub(crate) const FIELDS_HELP: &'static str = "Print only these comma-separated fields, in this order. The default prints the compact columns.";

    /// The help of `--long`, which `parse` replaces as it does that of
    /// `--fields`.
    pub(crate) const LONG_HELP: &'static str =
        "Add the long columns after the compact ones. The default prints only the compact columns.";

    /// The clap id of `--fields`, `crumbkit_fields`. A
    /// [`Call`](crate::Call) names the flag with it, and a tool that
    /// declares the flag by hand gives its argument this id.
    pub const FIELDS_ID: &'static str = "crumbkit_fields";

    /// The clap id of `--long`, `crumbkit_long`. A [`Call`](crate::Call)
    /// names the flag with it, and a tool that declares the flag by hand
    /// gives its argument this id.
    pub const LONG_ID: &'static str = "crumbkit_long";

    /// The clap id of `--full`, `crumbkit_full`. A [`Call`](crate::Call)
    /// names the flag with it, and a tool that declares the flag by hand
    /// gives its argument this id.
    pub const FULL_ID: &'static str = "crumbkit_full";

    /// Returns the view flags with every flag off, the same value as
    /// `ViewFlags::default()`.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            json: false,
            fields: Vec::new(),
            long: false,
            full: false,
        }
    }

    /// Returns the flags with `--json` set to `on`.
    #[must_use]
    pub const fn json(mut self, on: bool) -> Self {
        self.json = on;
        self
    }

    /// Returns the flags with `--long` set to `on`.
    #[must_use]
    pub const fn long(mut self, on: bool) -> Self {
        self.long = on;
        self
    }

    /// Returns the flags with `--full` set to `on`.
    #[must_use]
    pub const fn full(mut self, on: bool) -> Self {
        self.full = on;
        self
    }

    /// Returns the flags with `--fields` naming `names`, in that order. An
    /// empty list means that the caller passed no `--fields`. It is not a
    /// `const fn`, because a `const fn` cannot drop the list it replaces.
    #[must_use]
    pub fn fields(mut self, names: Vec<String>) -> Self {
        self.fields = names;
        self
    }

    /// Returns the view flags in `matches`, the matches of the deepest
    /// command that the caller typed.
    ///
    /// clap copies the value of a global argument to every command on the
    /// path, so `matches` holds a flag that the caller typed before the
    /// command path too. The flags' ids start with `crumbkit_`, so a tool's
    /// own argument cannot share an id with one of them.
    pub(crate) fn read(matches: &ArgMatches) -> Self {
        // The `try_` getters return an error for an id that the matches do
        // not know, which is every view flag of a tool without them, or for
        // a value of another type, where the plain getters panic.
        let flag = |id: &str| matches.try_get_one::<bool>(id).ok().flatten() == Some(&true);
        let fields = matches
            .try_get_many::<String>(Self::FIELDS_ID)
            .ok()
            .flatten()
            .map(|names| names.cloned().collect())
            .unwrap_or_default();
        Self {
            json: flag(Self::JSON_ID),
            fields,
            long: flag(Self::LONG_ID),
            full: flag(Self::FULL_ID),
        }
    }
}

impl Run {
    /// Returns the handle of a run that parsed `args`, the command line
    /// with the program name first, against `command` with clap alone,
    /// with the view flags `view`, the dry-run flag `dry_run` and the
    /// tool's `tool`, or the [`Stop`] of a run whose view flags cannot
    /// work together.
    ///
    /// [`parse`](crate::parse()) returns the `Run` of a tool that parses
    /// with crumbkit. A tool that parses with clap alone, or that parses
    /// the view flags its own way, builds it here:
    ///
    /// ```
    /// use clap::{CommandFactory, Parser};
    /// use crumbkit::Tool;
    /// use crumbkit::{DryRun, Run, ViewFlags};
    ///
    /// /// List the books in a small catalogue.
    /// #[derive(Parser)]
    /// struct Cli {
    ///     #[command(flatten)]
    ///     view: ViewFlags,
    /// }
    ///
    /// let args = ["shelf", "--json"];
    /// let cli = Cli::try_parse_from(args).unwrap();
    /// let run = Run::new(cli.view, DryRun::default(), Cli::command(), &Tool::new(), args);
    /// assert!(run.unwrap().is_json());
    /// ```
    ///
    /// `dry_run` is the [`DryRun`] that the command parsed, which
    /// [`Run::is_dry_run`] reports and `finish` marks the result with.
    /// A tool without the flag passes `DryRun::default()`, and the run is
    /// no dry run.
    ///
    /// The `Run` keeps `command`, which `finish` renders a listing's next
    /// step and a failure's [`Recovery::Run`](crate::Recovery::Run) call
    /// against, and the words of `args` after the program name, which
    /// [`Run::confirm`] repeats with `--yes`. It reads the terminal
    /// detection, output budget, JSON layout and exit codes of `tool`, so
    /// `finish` and `stream` print every code with the tool's name in
    /// crumbkit's own codes (ADR-0079).
    ///
    /// The `Run` reads no `--no-input` from the words, so
    /// [`Run::confirm`] fails without asking only when no person can
    /// answer at a terminal.
    ///
    /// A call into a branch below the root resolves the root's global
    /// arguments, such as `--json`, only when the root was built by
    /// parsing. A tree that never went through parsing, such as a fresh
    /// `Cli::command()` beside clap's `Cli::parse`, leaves out a `Next:`
    /// line or a recovery whose call names one.
    ///
    /// `finish` and `stream` check the view flags against the result as
    /// `parse` does: they refuse a view flag that the result cannot use and
    /// an unknown `--fields` name, after the handler has run.
    ///
    /// # Errors
    ///
    /// It returns the `Stop` of a refused command line, as [`parse`](crate::parse())
    /// does, when `--full` comes without `--json` or `--fields` comes with
    /// `--long` or `--full` (ADR-0093). The refusal prints on standard
    /// error, as text or with `--json` as one JSON document, before the
    /// tool's handler runs, and `main` returns the stop's code. A tool that
    /// prints the refusal elsewhere calls [`Run::new_to`].
    pub fn new<I, T>(
        view: ViewFlags,
        dry_run: DryRun,
        command: Command,
        tool: &Tool,
        args: I,
    ) -> Result<Self, Stop>
    where
        I: IntoIterator<Item = T>,
        T: Into<OsString>,
    {
        Self::new_to(&mut Sink::standard(), view, dry_run, command, tool, args)
    }

    /// Returns the handle of a run as [`Run::new`] does, and prints the
    /// refusal of view flags that cannot work together to `sink` in place
    /// of standard error.
    ///
    /// # Errors
    ///
    /// It returns the `Stop` that [`Run::new`] returns, after it printed
    /// the refusal to `sink`.
    pub fn new_to<I, T, O, E, R>(
        sink: &mut Sink<O, E, R>,
        view: ViewFlags,
        dry_run: DryRun,
        command: Command,
        tool: &Tool,
        args: I,
    ) -> Result<Self, Stop>
    where
        I: IntoIterator<Item = T>,
        T: Into<OsString>,
        O: Write,
        E: Write,
    {
        let json = view.json;
        let words: Vec<OsString> = args.into_iter().skip(1).map(Into::into).collect();
        match View::try_from(view) {
            Ok(view) => {
                let dry_run = dry_run.is_on();
                Ok(Self::parsed(view, command, words, dry_run, false, tool))
            }
            Err(refusal) => {
                let mut command = command;
                let spelling = Spelling::COLONS.for_tool(tool.tool_name(&command));
                let printing = Printing::of(tool);
                crate::events::exited(printing.exit(crate::codes::CLI_USAGE));
                let code = refusal.print(sink, json, spelling, printing, &mut command);
                let path = crate::command_path(&command, &words);
                Err(Stop::new(
                    Printed::Refusal,
                    code,
                    json,
                    command,
                    tool,
                    path,
                    words,
                ))
            }
        }
    }

    /// Returns the handle of a run that parsed `words`, the words after the
    /// program name, against `command`, with the view flags `view`, whether the
    /// caller passed `--dry-run` and `--no-input`, and the terminal detection,
    /// output budget, JSON layout and exit codes of `tool`.
    pub(crate) fn parsed(
        view: View,
        command: Command,
        words: Vec<OsString>,
        dry_run: bool,
        no_input: bool,
        tool: &Tool,
    ) -> Self {
        Self {
            words,
            dry_mode: dry_run,
            no_input,
            ..Self::stopped(view, command, tool)
        }
    }

    /// Replaces the view with `view`. A refusal that the tool printed in a
    /// form it chose uses it, so the `Stop` reports the printed form.
    pub(crate) fn set_view(&mut self, view: View) {
        self.view = view;
    }

    /// Returns the handle of a run with the view `view` that parsed against
    /// `command` with `tool`, without words. `parse` uses it after it
    /// printed help, the version or a refusal.
    pub(crate) fn stopped(view: View, command: Command, tool: &Tool) -> Self {
        let tool_name = tool.tool_name(&command);
        let budget = match tool.get_output().get_budget() {
            Some((bytes, _)) => bytes,
            None => budget::DEFAULT,
        };
        Self {
            view,
            command,
            words: Vec::new(),
            dry_mode: false,
            no_input: false,
            no_terminal: !tool.get_output().terminal_detection(),
            json_layout: tool.get_output().get_json_layout(),
            budget: budget::from_environment(budget, tool_name),
            spelling: Spelling::COLONS.for_tool(tool_name),
            exits: tool.get_failures().get_exits(),
        }
    }

    /// Returns the handle of a run of `command` without view flags, words
    /// or a tool record, for a test that needs any output.
    #[cfg(test)]
    pub(crate) fn of(command: Command) -> Self {
        Self::stopped(
            View::Text(crate::view::Table::Compact),
            command,
            &Tool::new(),
        )
    }
}
