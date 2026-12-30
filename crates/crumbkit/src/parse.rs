//! `parse`, which parses a tool's command line with crumbkit's help lines,
//! and prints help, the version or a refusal in crumbkit's formats.

use std::ffi::OsString;
use std::io::{BufRead, Write};

use clap::error::ErrorKind;
use clap::{Command, CommandFactory, FromArgMatches};

pub use self::refused::{Refused, Unparsed};
pub use self::stop::{Printed, Stop};

use self::attempt::{Attempt, attempt};
use self::help_word::{ask_for_help, has_topics, print_topic, topic_page, without_help};
use self::lines::add_help_lines;
use self::message::{command_line_refusal, names_group};
use self::page::print_page;
use self::pick::{Picking, Step};
use self::reach::reach;
use self::walk::{help_word, program_stem, walk};
use crate::{Run, Sink, Spelling, Tool};

mod attempt;
mod declared;
mod help_word;
mod lines;
mod message;
pub(crate) mod page;
pub(crate) mod pick;
pub(crate) mod reach;
mod refused;
mod stop;
pub(crate) mod suggestion;
#[cfg(test)]
pub(crate) mod tests;
pub(crate) mod walk;
mod walked;
mod withheld;

/// Parses the process's command line against `C`'s command with the tool's
/// `tool`, and returns the tool's parsed type and a [`Run`], which
/// holds the view flags, the command that it parsed against, the words
/// that the caller typed and what `tool` decides about printing.
///
/// A tool's `main` calls it in place of clap's `Cli::parse`, and passes the
/// returned `Run` to [`finish`](crate::finish()) with the handler's
/// result. `parse` reads the view flags that the tool's type flattens as
/// [`ViewFlags`](crate::ViewFlags) by their ids, before the tool's type
/// takes them, and reads [`DryRun`](crate::DryRun)'s `--dry-run` from the
/// deepest command in the same way, which
/// [`Run::is_dry_run`](crate::Run::is_dry_run) reports. A tool
/// without goal headings or topics passes `&Tool::new()`:
///
/// ```no_run
/// use std::process::ExitCode;
///
/// use clap::Parser;
/// use crumbkit::Tool;
/// use crumbkit::ViewFlags;
///
/// /// List the books in a small catalogue.
/// #[derive(Parser)]
/// #[command(name = "shelf")]
/// struct Cli {
///     #[command(flatten)]
///     view: ViewFlags,
/// }
///
/// fn main() -> ExitCode {
///     let parsed = crumbkit::parse::<Cli>(&Tool::new());
///     let (_cli, _run) = match parsed {
///         Ok(parsed) => parsed,
///         Err(stop) => return stop.exit_code(),
///     };
///     // Run the command, then return `crumbkit::finish(run, ...)`.
///     ExitCode::SUCCESS
/// }
/// ```
///
/// It behaves as [`parse_to`] does with a sink over the process's standard
/// streams. Help keeps clap's colours when standard output is a terminal and
/// the tool record detects terminals ([`Sink::styled`]), unless `NO_COLOR` or
/// the command's `ColorChoice` turns them off. A refusal and its group page
/// keep them on standard error by the rule of [`Sink::styled_errors`]
/// (ADR-0131, ADR-0133). Both need crumbkit's `color` feature, which turns on
/// clap's.
///
/// A tool that reads a refused command line before anything prints, such as
/// a tool that resolves its own aliases or prints its own failure document,
/// or a tool that builds its command at run time, calls [`try_parse_to`]
/// with a sink from [`Sink::standard`].
///
/// # Errors
///
/// Returns a [`Stop`] after crumbkit has printed help, the version or a
/// refusal. It holds the exit code for `main` to return, and whether the
/// caller asked for JSON.
pub fn parse<C: CommandFactory + FromArgMatches>(tool: &Tool) -> Result<(C, Run), Stop> {
    parse_from(tool, std::env::args_os())
}

/// Parses `args` against `C`'s command as [`parse`] parses the process's
/// command line. The first argument is the program name, as in clap's
/// `parse_from`.
///
/// # Errors
///
/// Returns a [`Stop`] after crumbkit has printed help, the version or a
/// refusal. It holds the exit code for `main` to return, and whether the
/// caller asked for JSON.
pub fn parse_from<C: CommandFactory + FromArgMatches>(
    tool: &Tool,
    args: impl IntoIterator<Item = impl Into<OsString>>,
) -> Result<(C, Run), Stop> {
    try_parse_to(&mut Sink::standard(), C::command(), tool, args).map_err(Unparsed::print)
}

/// Parses `args` against `C`'s command and prints help, the version or a
/// refusal to `sink`, and returns what [`parse_from`] would return. It is
/// [`try_parse_to`] with `C::command()` followed by [`Unparsed::print_to`] on
/// `sink`.
///
/// Tests and golden files call it with a sink over in-memory writers, as
/// they call [`finish_to`](crate::finish_to). Help and the version print as
/// plain text, unless the sink asks for styles with [`Sink::styled`], and
/// a refusal unless it asks with [`Sink::styled_errors`]. A sink from
/// [`Sink::standard`] that has not called [`Sink::styled`] also follows the
/// tool record's terminal detection for help, as [`try_parse_to`] does. The
/// styles need crumbkit's `color` feature. A topic prints as plain text to
/// every sink.
///
/// Before parsing, crumbkit walks the typed words down the tree to the
/// deepest command they name, and changes the help of each command on the
/// way, the root included. The walk reads each option's values as clap's
/// parser does, from the option's `Arg`, so an option's value that equals a
/// subcommand name, as in `shelf --fields books`, names no command.
///
/// A command that `tool` gives goals lists its subcommands under their
/// headings, as [`help::extend`](crate::help::extend) describes, below the
/// command's own `before_help` or `before_long_help`. crumbkit adds its
/// lines after the command's own `after_help` and `after_long_help`:
///
/// - `-h` ends with a line that names the visible global flags of the root
///   and of each command on the way, the root's first, such as ``Global
///   flags: --json, --fields <FIELD>, --long, --full. `shelf books list
///   --help` describes them.`` crumbkit hides those flags from `-h`, so `-h`
///   stays short and `--help` lists them in full.
/// - The root's help names the tool record's topics and crumbkit's `exit-codes`
///   topic on one line, such as ``Topics: catalogue, exit-codes. `shelf
///   help <TOPIC>` prints one.``, in `-h` and in `--help`. A root without
///   subcommands and without topics of the tool's own has no such line.
/// - When `tool` has
///   [`Help::aliases`](crate::help::Help::aliases), the clap
///   root's `-h` and `--help` name the aliases on one line, such as
///   ``Aliases: firsts, mine. `shelf aliases list` shows what each
///   runs.`` Only a run that prints the clap root's help calls the tool
///   record's function.
/// - The help of a command with a visible subcommand ends with a line that
///   opens one of them, such as `Next: shelf books <COMMAND> -h`, in `-h`
///   and in `--help`.
///
/// When the deepest command typed has a [`Leaf`](crate::help::Leaf) in
/// `tool`, its help gains the leaf's sections after the options and before
/// crumbkit's lines:
///
/// - `-h` and `--help` list the leaf's examples under `Examples:`, each as
///   the full command line, such as `shelf books list --all`. A word that a
///   shell would split or expand prints in single quotes. `--help`
///   prints each example's description on the next line, in the layout of
///   clap's long options.
/// - `-h` and `--help` list the leaf's notes (`Leaf::notes`) under `Notes:`
///   right after the examples, each on its own line indented as an example
///   line is.
/// - `--help` lists the row type's columns under `Columns:` and the columns
///   that `--long` adds under `Columns that --long adds:`, each with the
///   first paragraph of its field's doc comment, which crumbkit reads from
///   the row type's JSON Schema. When the row type names
///   [`Row::TEXT_COLUMNS`](crate::Row::TEXT_COLUMNS), those come first under
///   `Columns of the text table:`, and the rest of its `COLUMNS` follow under
///   `Columns that --long or --json adds:`. crumbkit builds the schema only
///   when a word before any `--` reads as the flag `--help`, so a run that prints
///   no long help never builds it.
/// - `-h` of a leaf whose document has columns ends with a line such as
///   `Next: shelf books list --help explains each column.` A prose
///   document has no columns, so its leaf has neither the line nor the
///   column sections. A headed document's line says `explains each JSON
///   field`, and its section lists the JSON fields that `--fields` selects.
/// - `-h` and `--help` of a leaf that declares its
///   [`Effects`](crate::help::Effects) print them on one line before
///   crumbkit's lines, such as `Effects: destructive, idempotent,
///   closed-world.` A leaf without effects prints no such line.
///
/// A leaf off the typed path, and a leaf whose path names no command, leave
/// every help page unchanged.
///
/// crumbkit answers the word `help` in place of clap, whose generated
/// `help` subcommand it turns off. It answers `help` as the next word below
/// any command with subcommands, and directly after the program name when
/// the root has subcommands or the tool record has topics:
///
/// - `shelf help` prints what `shelf --help` prints, whose `Topics:` line
///   names each topic.
/// - `shelf help catalogue` prints the text of the topic `catalogue`. A root
///   command or alias with that name wins over the topic. Topics belong to
///   the root, so `shelf books help catalogue` names no command. A root with
///   its own command named or aliased `help` has no topics. crumbkit reads
///   the words after `help` with the root's options and the global options,
///   as it reads the words before parsing, so a flag or an option with its
///   value after the topic's name, as in `shelf help catalogue --fields
///   title`, still prints the topic, and the value of an option names no
///   topic.
/// - `shelf help exit-codes` lists crumbkit's exit codes 0, 1 and 2 and then
///   the [`Exit`](crate::tool::Exit) codes of the tool record, each with its
///   meaning. It leaves out 2 when the tool record lists another exit for a
///   refused command line. A topic of the tool's own named `exit-codes` never
///   prints, because crumbkit's topic has the name.
/// - Any other `help` command line drops the word `help` and asks for
///   `--help`. crumbkit puts `--help` directly after the last word after
///   `help` that names something, which is a word before any `--` that does
///   not start with `-` and is no option's value, or in the place of `help`
///   when no word qualifies. clap then meets `--help` before the flags and
///   options that follow the command's words. `shelf help
///   books show` and `shelf books help show` print what `shelf books show
///   --help` prints, `shelf books help` prints what `shelf books --help`
///   prints, `shelf help --json` prints what `shelf --help --json` prints,
///   and clap refuses a word that names no command, as in `shelf help
///   comets` or `shelf books help shwo`.
///
/// A command without subcommands reads `help` as an ordinary word, such as
/// the value of a positional argument. A command with its own subcommand
/// named or aliased `help` lets clap parse that subcommand.
///
/// Help, the version and a topic print to the sink's output writer, and the
/// exit code is 0, also when the reader closed the pipe early.
///
/// [`try_parse_to`] returns a refused command line unprinted, and
/// [`Refused::print_to`] prints it as the paragraphs below describe.
///
/// A command line that clap refuses prints as a failure with the code
/// `<tool>::cli::usage`, and the exit code is 2.
/// The message is clap's error on one line, and the recovery runs the `-h` of
/// the deepest typed command that has a help flag, so a refusal at a command
/// that turned its help flag off names the help of the nearest command above it
/// that has one. When no command on the typed path has a help flag, the
/// recovery offers no step and gives that as its reason. In text, clap's usage
/// prints under the message as one `usage:` line for each form. When the tool's
/// refusal function returns a call that renders and whose line parses, the
/// first such call is the recovery and the `-h` call, when there is one, is the
/// first alternative, as shelf's golden file
/// [`books-show-2-comma-5.stderr`][books-show-2-comma-5] shows. When the tool's
/// hint function from [`Leaf::refusal_hint`](crate::help::Leaf::refusal_hint)
/// or [`Failures::refusal_hint`](crate::tool::Failures::refusal_hint) returns a
/// sentence, the sentence is the recovery as a hint, and the `-h` call, when
/// there is one, and then the kept calls are the alternatives. A `--limit`
/// above its bound keeps its `--all` recovery and offers the hint and the calls
/// after crumbkit's own alternatives.
///
/// clap suggests from every name that a flag or a subcommand accepts. When
/// it suggests a hidden alias, such as `--max` of `--limit`, the message
/// names the real flag or subcommand instead, once. The message leaves out a
/// suggested flag or subcommand that the tool hid, and leaves out clap's tip
/// when it suggests nothing else.
///
/// A command line that names a group with visible subcommands, such as
/// `shelf books`, prints that group's short `-h` page to the output writer
/// and ends with code 0, as `shelf books -h` does (ADR-0225). A group
/// followed by `--`, or the tool's root named alone, is refused: the group's
/// page goes to the error writer. With `--json`, that refusal prints to the
/// output writer as one
/// `<tool>/failure/v1` document, as a failure does with `finish`, with the
/// message ``the command `shelf books` needs a subcommand``. The
/// walk finds `--json` in the words before any `--` where clap reads it as a
/// flag, so a value of an option that allows hyphen values, as in
/// `--pattern --json`, is no request for JSON.
///
/// # Errors
///
/// Returns a [`Stop`] after crumbkit has printed help, the version or a
/// refusal. It holds the exit code for `main` to return, and whether the
/// caller asked for JSON.
///
/// [books-show-2-comma-5]: https://github.com/crumbkit/crumbkit/blob/main/examples/shelf/tests/golden/books-show-2-comma-5.stderr
pub fn parse_to<C: CommandFactory + FromArgMatches>(
    sink: &mut Sink<impl Write, impl Write, impl BufRead>,
    tool: &Tool,
    args: impl IntoIterator<Item = impl Into<OsString>>,
) -> Result<(C, Run), Stop> {
    try_parse_to(sink, C::command(), tool, args).map_err(|unparsed| unparsed.print_to(sink))
}

/// Parses `args` against `command` as [`parse_to`] does, and prints help,
/// the version or a topic to `sink`. It returns a refused command line
/// unprinted, as a [`Refused`] inside [`Unparsed::Refused`], which
/// [`Refused::print_to`] prints as `parse_to` prints it.
///
/// A tool calls it when it needs the refusal before anything prints, or when
/// it builds its command at run time, so `command` differs from what `C`
/// derives. With a sink from [`Sink::standard`], it reads terminals as
/// [`parse`] does: help carries clap's colours when standard output is a
/// terminal and the tool record detects terminals, and the picker reads the
/// process's standard input and writes to its standard error.
/// [`Unparsed::print`] then prints what it returned:
///
/// ```no_run
/// use std::process::ExitCode;
///
/// use clap::{CommandFactory, Parser};
/// use crumbkit::{Sink, Tool, Unparsed, ViewFlags};
///
/// /// List the books in a small catalogue.
/// #[derive(Parser)]
/// #[command(name = "shelf")]
/// struct Cli {
///     #[command(flatten)]
///     view: ViewFlags,
/// }
///
/// fn main() -> ExitCode {
///     let parsed = crumbkit::try_parse_to::<Cli>(
///         &mut Sink::standard(),
///         Cli::command(),
///         &Tool::new(),
///         std::env::args_os(),
///     );
///     let (_cli, _run) = match parsed {
///         Ok(parsed) => parsed,
///         Err(Unparsed::Refused(refused)) => {
///             // The tool reads `refused.typed()` and `refused.culprit()`
///             // here, and prints the refusal when it has no other answer.
///             return refused.print().exit_code();
///         }
///         Err(unparsed) => return unparsed.print().exit_code(),
///     };
///     // Run the command, then return `crumbkit::finish(run, ...)`.
///     ExitCode::SUCCESS
/// }
/// ```
///
/// Each parse function hands clap's matches to `C::from_arg_matches_mut`,
/// and a derived type takes each value out of them, so the matches no
/// longer report each value's source. A tool that reads the sources wraps
/// its type in one that clones the matches first, as the [parsing
/// docs][keep-matches] show.
///
/// A refused `help` command line keeps both of its forms. `shelf help
/// comets` is refused as `shelf comets --help`, so [`Refused::typed`]
/// returns `help` and `comets`, [`Refused::parsed`] returns `comets` and
/// `--help`, and [`Refused::culprit`] returns `comets`.
///
/// # Errors
///
/// Returns [`Unparsed::Stopped`] after crumbkit has printed help, the
/// version or a topic, and [`Unparsed::Refused`] for a refused command line,
/// which nothing has printed.
///
/// [keep-matches]: https://github.com/crumbkit/crumbkit/blob/main/docs/behaviour/parsing/README.md#reading-claps-matches-after-parsing
pub fn try_parse_to<C: FromArgMatches>(
    sink: &mut Sink<impl Write, impl Write, impl BufRead>,
    command: Command,
    tool: &Tool,
    args: impl IntoIterator<Item = impl Into<OsString>>,
) -> Result<(C, Run), Unparsed> {
    sink.following_terminal(
        || tool.get_output().detects(crate::sink::stdout_is_terminal),
        |sink| run(sink, command, tool, args),
    )
}

/// Parses `args` against `command` as [`parse_to`] describes, without
/// printing a refusal. With the `tracing` feature, parsing runs inside the
/// `crumbkit.parse` span, which records the exit code when parsing ends the
/// run (ADR-0030). A refusal keeps the span, and records its exit code there
/// when it prints.
fn run<C, I, T, O, E, R>(
    sink: &mut Sink<O, E, R>,
    command: Command,
    tool: &Tool,
    args: I,
) -> Result<(C, Run), Unparsed>
where
    C: FromArgMatches,
    I: IntoIterator<Item = T>,
    T: Into<OsString>,
    O: Write,
    E: Write,
    R: BufRead,
{
    #[cfg(feature = "tracing")]
    let span = crate::trace::spans::parse();
    #[cfg(feature = "tracing")]
    let _entered = span.enter();
    // crumbkit's own codes print with the tool's name in place of `crumbkit`
    // (ADR-0079).
    let spelling = Spelling::COLONS.for_tool(tool.tool_name(&command));
    let standard = sink.is_standard();
    let parsed = read(sink, command, tool, spelling, args, standard);
    #[cfg(feature = "tracing")]
    if let Err(Unparsed::Stopped(stop)) = &parsed {
        crate::trace::spans::exited(&span, stop.exit());
    }
    parsed
}

/// Parses `args` against `command` as [`parse_to`] describes, and returns a
/// refusal unprinted. `standard` says that `sink` is over the process's
/// standard streams, as [`Sink::standard`] makes it: help for a styled sink
/// then prints through clap's `Error::print`, and the tool record's picker
/// reads the process's standard input and writes to its standard error.
/// Otherwise help goes to the sink's output writer, and the picker uses the
/// sink's input and error writer.
fn read<C, I, T, O, E, R>(
    sink: &mut Sink<O, E, R>,
    mut command: Command,
    tool: &Tool,
    spelling: Spelling,
    args: I,
    standard: bool,
) -> Result<(C, Run), Unparsed>
where
    C: FromArgMatches,
    I: IntoIterator<Item = T>,
    T: Into<OsString>,
    O: Write,
    E: Write,
    R: BufRead,
{
    let mut args: Vec<OsString> = args.into_iter().map(Into::into).collect();
    if cfg!(windows) {
        program_stem(&mut args);
    }
    // A refusal reports the words as the caller typed them. Only a run
    // that changes a word keeps a copy, so a run that types no `help`
    // allocates no copy.
    let mut typed: Option<Vec<OsString>> = None;
    // The words that the getters read, which only a run that answers `help`
    // or picks copies (ADR-0136).
    let mut caller: Option<Vec<OsString>> = None;
    // crumbkit answers `help` itself. clap propagates the setting to every
    // subcommand, so no `Commands:` list shows clap's `help` line, and
    // `Command::build` copies no subtree into a generated help tree.
    command = command.disable_help_subcommand(true);
    // A lazy group builds its subcommands when the typed words name it, and
    // before anything below reads them (ADR-0246).
    reach(&mut command, args.get(1..).unwrap_or_default());
    crate::events::typed(&command, &args, spelling);
    // The tool record's root, which is the clap root unless `Help::root` names
    // a subcommand, answers `help` with topics when it has subcommands or
    // the tool declares topics, and then it also has crumbkit's
    // `exit-codes` topic. A command named or aliased `help` below the root
    // takes the word, so no topic can print.
    let root = tool.get_help().root_in(&command);
    let has_topics = has_topics(&command, root, tool);
    if let Some(help) = help_word(&command, root, has_topics, &args) {
        if help.at_root
            && let Some(page) = topic_page(&command, tool, &args, help.position)
        {
            let stop = print_topic(sink, command, tool, &args, help.position, &page);
            return Err(Unparsed::Stopped(stop));
        }
        typed.get_or_insert_with(|| args.get(1..).unwrap_or_default().to_vec());
        caller = Some(without_help(&args, help.position));
        // The words after `help` can name a lazy group too.
        reach(&mut command, caller.as_deref().unwrap_or_default());
        ask_for_help(&command, &mut args, help.position);
    }
    // A leaf's `--help` describes its columns from the row type's JSON
    // Schema, so crumbkit builds the schema only when the walk reads
    // `--help` as a flag, also after the `help` rewrite above.
    let walked = walk(&command, &args);
    // No `Run` exists before parsing, so a refusal and a `Stop` take
    // `--json` from the walk.
    let (path, long_help, json) = (walked.path, walked.long_help, walked.json);
    #[cfg(feature = "tracing")]
    crate::trace::spans::command(&path);
    // Only a run that prints the clap root's help reads the aliases.
    let at_root = walked.help && path.is_empty();
    add_help_lines(&mut command, tool, has_topics, at_root, &path, long_help);

    // `Run::confirm` repeats the typed words, so they outlive parsing.
    let mut words = args.get(1..).unwrap_or_default().to_vec();
    let mut parsed = attempt::<C>(&mut command, args, tool);
    // A command line that leaves out a required argument can have it
    // picked, one argument at a time, and parses again after each pick.
    if let Some(picker) = pick::picker(tool) {
        let mut picking = Picking::new(picker, standard);
        let mut picked = 0;
        while let Err(error) = &parsed
            && pick::wanted(error)
        {
            typed.get_or_insert_with(|| words.clone());
            caller.get_or_insert_with(|| words.clone());
            match picking.pick(sink, &mut command, tool, &mut words, json, spelling) {
                Step::Picked => picked += 1,
                Step::Refuse => break,
                Step::Stop(code) => {
                    let words = caller.unwrap_or(words);
                    let stop = Stop::new(Printed::Failure, code, json, command, tool, path, words);
                    return Err(Unparsed::Stopped(stop));
                }
            }
            let args = pick::args(&command, &words);
            parsed = attempt::<C>(&mut command, args, tool);
        }
        if picked > 0 && parsed.is_ok() {
            pick::echo(sink, &command, &words);
            crate::events::picked(picked);
        }
    }
    let error = match parsed {
        Ok(Attempt {
            parsed,
            view: Ok(view),
            no_input,
            dry_run,
        }) => {
            return Ok((
                parsed,
                Run::parsed(view, command, words, dry_run, no_input, tool),
            ));
        }
        Ok(Attempt {
            view: Err(refusal), ..
        }) => {
            let output = stop::stopped(json, command, tool);
            let refused = Refused::new(*refusal, None, path, output, words, typed, caller);
            return Err(Unparsed::Refused(refused));
        }
        Err(error) => error,
    };
    let error = group_help::<C>(&mut command, &path, root.len(), &words, tool, error);
    if matches!(
        error.kind(),
        ErrorKind::DisplayHelp | ErrorKind::DisplayVersion
    ) {
        let code = print_page(sink, &error, standard);
        let printed = if error.kind() == ErrorKind::DisplayHelp {
            crate::events::helped(&command, &path, long_help, code);
            Printed::Help
        } else {
            crate::events::exited(code);
            Printed::Version
        };
        let words = caller.unwrap_or(words);
        let stop = Stop::new(printed, code, json, command, tool, path, words);
        return Err(Unparsed::Stopped(stop));
    }
    let refusal = command_line_refusal::<C>(&mut command, tool, &path, &error, &words);
    let output = stop::stopped(json, command, tool);
    let refused = Refused::new(refusal, Some(error), path, output, words, typed, caller);
    Err(Unparsed::Refused(refused))
}

/// Returns clap's help request for the group that `words` name alone, when
/// `error` refused them because they stop at a group with visible
/// subcommands (ADR-0225), so the run prints the group's `-h` page as `-h`
/// does. It returns `error` for every other refusal, and when the group does
/// not answer `-h`, as when the tool turned its help flag off.
fn group_help<C: FromArgMatches>(
    command: &mut Command,
    path: &[String],
    root_len: usize,
    words: &[OsString],
    tool: &Tool,
    error: clap::Error,
) -> clap::Error {
    if !names_group(command, path, root_len, &error, words) {
        return error;
    }
    let mut asked = words.to_vec();
    asked.push(OsString::from("-h"));
    let args = pick::args(command, &asked);
    // The probe parses a copy, because a parse that clap refuses leaves the
    // command in a state that words the refusal of the original line wrongly.
    match attempt::<C>(&mut command.clone(), args, tool) {
        Err(help) if help.kind() == ErrorKind::DisplayHelp => help,
        _ => error,
    }
}
