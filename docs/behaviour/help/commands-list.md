# Commands list

This page covers `<tool> commands list [PATH]...`, which lists one branch of
a tool's command tree with each command's arguments, examples and columns,
so an agent loads a subtree in one call instead of paging through help.
[`crumbkit::commands`](../../../crates/crumbkit/src/commands.rs) describes
`CommandsList` and how a tool mounts it.

## Mounting the command

The tool adds the command to its own clap types. `parse` adds no command
and answers none, so a tool that does not want the export leaves it out,
and the command's help, goal heading, leaf and examples are the tool's.
`commands` is a resource and `list` its verb, `CommandsList` flattens
`Page`, and the root flattens `ViewFlags` and `NoInput`, so the command
passes crumbkit-test's checks without an opt-out. The command sits at the
root or below the tool's [`Help::root`](../../../crates/crumbkit/src/help.rs),
where the not-found recovery runs it with the visible commands that `PATH`
reached.

Why: ADR-0026.

## What it lists

`list` reads the command tree that the run's `Run` holds, which is the
tree that `parse` returns, so the listing shows the commands the tool kept at
run time. It builds that whole tree through `Run::command` before it reads
it, so it also sees each command that a `Command::defer` closure adds.

- A hidden command and everything below it are left out, as help leaves them
  out. An unknown or hidden command fails, and its message names only the
  visible commands before it.
- The rows leave out the help and version flags, which are the same on every
  command and which `parse` changes, so the rows are the same whether or not
  the tree went through `parse`. A global argument is listed once.
- An argument's environment variable is left out, because crumbkit does not
  enable clap's `env` feature and so cannot read it.

The two failure codes of `commands list` are fixed by crumbkit, as
`<tool>::cli::usage` is, and are not listed in a `CODES` list.

Why: ADR-0026, ADR-0001.

## Rows

Every row has every field except `goals` and `prints_no_result`, with
`null` or an empty list for what a command lacks, so a program reads every
row the same way.

- An entry of `arguments` has [`after_double_dash`](after-double-dash/README.md),
  `true` for `last`, and [`value_optional`](value-optional/README.md) for
  an optional value.
- Each entry of `arguments` has `value_hint`, the kebab-case name of the
  clap `ValueHint` of the argument, such as `file-path`, `dir-path` or
  `any-path`, and `null` when clap reports none. clap reports `any-path` for
  an argument that parses to a `PathBuf`, so such an argument has a hint
  without any attribute, and `#[arg(value_hint = ValueHint::FilePath)]`
  narrows it. A file picker can use it.
- `effects` holds the leaf's effects, or `null` when it declares none
  ([effects](../effects/README.md#declaring-effects)).
- `writes` holds the write guards, or `null` for a read-only command or one
  without guards ([write guards](../effects/write-guards.md)).
- `form` is `document`, `stream`, `bytes` or `headed` for a leaf with a
  document and `null` for one without ([streams](../output/streams.md),
  [bytes](../output/shapes/README.md#bytes),
  [headed bytes](../output/shapes/README.md#headed-bytes)).
- `line` holds the form of each row's own text line, such as
  `<NAME>: <ABOUT>`, or `null` when the leaf's rows print a table or the
  leaf has no document
  ([rows with their own text line](../output/shapes/README.md#rows-with-their-own-text-line)).
- `children` holds the field whose items each row prints as lines under
  it, such as `components`, or `null` when the rows print no such lines or
  the leaf has no document
  ([rows with children](../output/shapes/README.md#rows-with-children)).
- `children_help` holds the text that help prints after `Children: `, or
  `null` when `children` is `null`.
- `columns` lists a headed leaf's JSON fields that `--fields` selects,
  ending with `text` and `base64` when the row has them.
- `exits` lists the exit codes that the tool declares for the command, each
  with its first code in `exit`, its last code in `last` and its meaning.
  `last` equals `exit` for a single code and is greater for a range. crumbkit's own 0, 1 and 2 are the same for every
  command, so the rows leave them out ([exit codes](../failures/exit-codes.md)).
- `goals` lists the goal headings of a group's help page in the page's
  order, each with its `heading` and the names of its `commands`, such as
  `{"heading": "Read", "commands": ["list", "show"]}`. It holds what the
  help page prints, so a hidden subcommand and a goal whose subcommands are
  all hidden are left out, and so are the `Verbs` and `Commands` headings
  that help adds for subcommands that no goal names. A row of a command
  without goal headings has no `goals` key
  ([goal headings](headings/README.md)).
- `prints_no_result` is `true` on the row of a leaf that declares that its
  command prints no result, and every other row has no `prints_no_result`
  key. Such a row and the row of a leaf without a document both have
  `form: null`, and this field tells them apart: the first command offers
  none of `--fields`, `--long` and `--full`, and the second offers all
  three. `--fields prints_no_result` writes `null` for a row without the
  field, as it does for `goals`
  ([commands that print no result](../output/shapes/README.md#a-command-that-prints-no-result)).
- `built_in` is `true` for a command that crumbkit provides
  ([built-in commands](built-in/README.md)).

The text table shows only each path and about text, because nested lists
would print as compact JSON in a cell, and ends with a note naming every
code and `<tool> help exit-codes`. The default text prints no note.
`--json --full` prints the arguments, examples, columns, exit codes and
goals. The schema of the
`<tool>/commands-list/v1` document is checked in
([schemas](../schemas/README.md)). `commands list` prints only crumbkit's two
formats, and crumbkit-markdown writes a Markdown [reference](reference.md)
from its JSON document.

Why: ADR-0026, ADR-0016, ADR-0037, ADR-0039, ADR-0041, ADR-0047, ADR-0064,
ADR-0065, ADR-0103, ADR-0120, ADR-0168, ADR-0169, ADR-0198, ADR-0312.
