# Parsing

This page covers how a tool parses its command line with crumbkit: the
`parse` call in `main`, the `Stop` it returns when it ends the run itself,
the command tree that it hands on to `finish`, command lines that crumbkit
refuses, `try_parse_to`, which returns a refusal unprinted, and how a tool
keeps clap's matches after parsing. [Aliases](aliases.md) and
[shell completion](completion.md) have pages of their own.

## Parsing in main

A tool's `main` parses with [`parse`](../../../crates/crumbkit/src/parse.rs)
in place of clap's `Cli::parse`. `parse` returns the exit code instead of
calling `process::exit`, so every invocation ends by returning from `main`.
Tests run the same parse in memory through `parse_to`, which writes to a
sink of in-memory writers. The rustdoc of `parse`, `parse_from` and
`parse_to` states what each prints and the help lines that crumbkit adds.

A sink asks for no styles by default, so `parse_to` writes plain help. A
sink built with `Sink::styled(true)` receives help with clap's styles when
crumbkit's `color` feature is on, so a tool or a test can render help for a
terminal through its own writer ([help](../help/README.md)). `parse_to` and
`try_parse_to`, and so `parse` and `parse_from`, style help for a sink from
`Sink::standard` when standard output is a terminal and terminal detection is
on. That decision lasts for the one parse, and `Sink::standard().styled(false)`
keeps help plain.

On success, `parse` returns the tool's parsed type and a
[`Run`](../../../crates/crumbkit/src/output.rs). The `Run` holds the view flags,
the command tree, the tool record's settings, the words the caller typed,
and whether the caller passed `--no-input` or `--dry-run`. `Run::confirm` repeats those words with
`--yes` in its recovery.

A tool flattens [`ViewFlags`](../../../crates/crumbkit/src/output/build.rs)
into its clap types to accept `--json`, `--fields`, `--long` and `--full`.
`parse` reads them before the tool's type takes its values, so a handler
reads them through the `Run`. `parse` finds them by their clap ids,
`crumbkit_json`, `crumbkit_fields`, `crumbkit_long` and `crumbkit_full`,
which `ViewFlags::JSON_ID`, `ViewFlags::FIELDS_ID`, `ViewFlags::LONG_ID`
and `ViewFlags::FULL_ID` hold. A tool that declares the flags by hand
gives its arguments these ids, and a `Call` names a view flag by its
constant, as in `Call::new(&["books", "list"]).arg(ViewFlags::JSON_ID)`.
A tool's own argument with the id `json` is never read as a view flag.
It cannot have the long name of a view flag on a command that the global
flag reaches, because clap's debug asserts panic on two arguments of one
command with the same long name. A tool that does not flatten
`ViewFlags` parses with every view flag off.

A tool that parses with clap alone builds its `Run` with `Run::new(view,
dry_run, command, &TOOL, args)`, where `dry_run` is the `DryRun` that the
command parsed, or `DryRun::default()` in a tool without the flag, and `args` is
the argv with the program name first. `Run::new` returns `Err` with the
`Stop` of a refused command line when `--full` comes without `--json` or
`--fields` comes with `--long` or `--full`, after it printed the refusal on
standard error, so a tool's `main` returns the stop's code as it does after
`parse`. `Run::new_to` prints the refusal to a sink instead. `Run::new`
keeps the words for the `--yes` recovery. It reads no `--no-input`.

A tool with aliases passes its arguments through `Aliases::expand` before it
parses, and passes the `Command` that `expand` read to `try_parse_to`, as the [aliases page](aliases.md) describes.
A tool that reads a refused command line before it prints calls `try_parse_to`
([a refusal that the tool prints](refusals/README.md#a-refusal-that-the-tool-prints)).

Why: ADR-0015, ADR-0076, ADR-0086, ADR-0002, ADR-0102, ADR-0208.

## The Stop of a run that parse ended

When `parse` prints help, the version or a refusal, it ends the run and returns
a [`Stop`](../../../crates/crumbkit/src/parse/stop.rs) in place of a bare
`ExitCode`. `try_parse_to` returns the `Stop` of help or the version inside
`Unparsed::Stopped`, and `Refused::print` returns the `Stop` of a refusal. A
tool's `main` returns `stop.exit_code()`. A tool that prints more before it
exits reads `Stop::run`, whose `Run::is_json` says whether the caller
asked for JSON, or, after `Refused::as_json`, which form the refusal printed in.
`Stop::exit` returns the same exit code as a `u8`: 0 after help or the version,
the code that the tool record lists for a refused command line, which is 2
unless an exit lists the refusal, and 1 when the page could not be written. A
tool that records the exit of a stopped run, such as in a log of its own, or
passes it on reads that number, because an `ExitCode` cannot be read back.
`Stop::printed` returns a `Printed` that says what printed before the run ended:
`Help` for `-h`, `--help` or the word `help`, `Version`, `Topic` for a topic
that `help` at the root prints, and `Refusal` for a refused command line or
for view flags that cannot work together. A tool that records the outcome of a stopped run in a history of its own
reads it, because the number is 0 after help, the version and a topic alike.
`Printed` is `#[non_exhaustive]`. A `Stop` offers `path`, `flags` and `value` as
a `Refused` does, and they read the caller's words in the same way, so a tool
that prints a note after a help page reads a global option such as `--format`
from it, and `tool help planets` reports no flags. The `Run`, the path and
the words inside a `Stop` sit in a `Box`, which costs one allocation only on a
run that `parse` ends.

Why: ADR-0002, ADR-0089, ADR-0107, ADR-0111, ADR-0136, ADR-0160.

## The command tree after parsing

Help pages, the `Next:` lines of listings and the calls in recoveries are
rendered from the `clap::Command` that the tool builds at run time, which
may hide or remove commands. The `Run` that `parse` returns holds that
tree.

- The `Run` keeps the tree as parsing left it, with the root and each
  command on the typed path built.
- `finish` builds only the branch below the root that a call names, or the
  whole tree for a call to the root.
- The commands that read the whole tree, such as `commands list` and the
  [schema commands](../schemas/commands.md), build it through
  `Run::command`.

Those commands therefore take `&mut Run`, `finish` takes the `Run`
by value because nothing reads it after, a handler that reads the tree runs
before `finish`, and the work of a run grows with the command typed. A
`Call` that does not resolve against the tree is left out,
or prints as `Recovery::None`. crumbkit prints a hidden command or flag only
where the caller typed it. The rustdoc of
[`Run::command`](../../../crates/crumbkit/src/output.rs) states what it
builds.

Why: ADR-0015, ADR-0076, ADR-0094.

## Refusals

[Refusals](refusals/README.md) has its own page: refused command lines and a refusal that the tool prints.

## Reading clap's matches after parsing

`parse` and the other parse functions accept any tool type that implements
`clap::FromArgMatches`, and hand clap's `ArgMatches` to the type's
`from_arg_matches_mut`. A type that clap derives takes each value out of
the matches there. clap removes the whole entry of each argument that the
type takes, so `ArgMatches::value_source` answers `None` for that argument
afterwards.

A tool that needs each value's source, such as whether a value came from
the command line, an environment variable or a default, can keep the
matches without parsing the command line a second time. It wraps its
derived type in a type whose `FromArgMatches` implementation clones the
matches before the derived type takes the values:

```rust
struct WithMatches {
    cli: Cli,
    matches: ArgMatches,
}

impl FromArgMatches for WithMatches {
    fn from_arg_matches(matches: &ArgMatches) -> Result<Self, clap::Error> {
        Self::from_arg_matches_mut(&mut matches.clone())
    }

    fn from_arg_matches_mut(matches: &mut ArgMatches) -> Result<Self, clap::Error> {
        let kept = matches.clone();
        Cli::from_arg_matches_mut(matches).map(|cli| Self { cli, matches: kept })
    }

    fn update_from_arg_matches(&mut self, matches: &ArgMatches) -> Result<(), clap::Error> {
        self.update_from_arg_matches_mut(&mut matches.clone())
    }

    fn update_from_arg_matches_mut(&mut self, matches: &mut ArgMatches) -> Result<(), clap::Error> {
        let kept = matches.clone();
        self.cli.update_from_arg_matches_mut(matches)?;
        self.matches = kept;
        Ok(())
    }
}
```

The tool parses with `try_parse_to`, which takes `Cli::command()` because
`WithMatches` derives no `CommandFactory`, and prints a refusal through the
`Unparsed` it returns:

```rust
let parsed = crumbkit::try_parse_to::<WithMatches>(
    &mut Sink::standard(),
    Cli::command(),
    &TOOL,
    std::env::args_os(),
)
.map_err(crumbkit::Unparsed::print);
```

The tool reads a subcommand's sources through
`ArgMatches::subcommand_matches`.
crumbkit reads `--json`, `--dry-run`, `--no-input` and the view flags from
the matches before the tool's type runs, so the wrapper changes nothing
that crumbkit reads or prints. Each parse clones the matches once. When
crumbkit refuses a command line, it parses the line of each
call that the tool's refusal function returns. Those parses clone the
matches too.
[`matches.rs`](../../../crates/crumbkit/tests/matches.rs) runs the wrapper.
