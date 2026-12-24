# Command reference

This page covers the Markdown reference of every command of a tool, which
crumbkit-markdown renders and `cargo crumbkit docs` writes.
[crumbkit-markdown](../../../crates/crumbkit-markdown/README.md) describes
`render`.

## The reference

crumbkit-markdown's `render` reads the `<tool>/commands-list/v1` document
that `<binary> commands list --all --json --full` prints and returns one
CommonMark file ([commands list](commands-list.md)). The reference therefore
needs no access to the tool's code and says what the tool's help says.
crumbkit-markdown depends on crumbkit only for `Effects::line`,
`Effects::writes_line`, `help::STREAM_LINE`, `help::BYTES_LINE`,
`help::HEADED_LINE`, `help::text_line` and `help::children_line`, so the
effects, writes, `Output:`, `Text:` and `Children:` lines use help's own
wording.

The file opens with the title `Commands of <root>` and a line saying that
the reference is generated from the tool's help. Each command then has a
section in the document's depth-first order. The heading is the command line
in a code span. The section holds these parts:

- the long description and a `Commands` list that links to each subcommand;
- an `Arguments` list, whose items end with the facts that help shows:
  whether the argument is required or what can be given in its place,
  whether it takes several values, its possible values, its defaults, and
  whether it works after every subcommand;
- the examples as fenced `sh` blocks;
- the columns and the columns that `--long` adds, or for a command whose
  `form` is `headed` the JSON fields that `--fields` selects, under a
  heading that says so;
- the effects line, the writes line, and the `Output:` line that help
  prints for a command whose `form` is `stream`, `bytes` or `headed`, and
  the `Text:` line for a command whose `line` is not `null`, with the form
  in a code span, and the `Children:` line for a command whose
  `children_help` is not `null` and whose `form` is not `headed`, with the
  text escaped as other help text is;
- an `Exit codes` list.

The reference escapes the inline markup characters of help text and the
block markers at the start of a line, and keeps its code spans and line
breaks. Help text is plain text, so a character such as `*` or `<` prints as
written.

A link to a command uses the anchor that GitHub gives its heading: the text
lowercased, spaces turned into dashes, and other punctuation dropped.
`render` fails when two commands, or a command and the title, have one
anchor, because a link to the second would reach the first. It also fails on
a document that holds one page of a longer listing, so the reference never
leaves a command out.

## The reader

`render` reads the document through `crumbkit_markdown::commands::CommandsList`,
which cargo crumbkit's `weigh`, `tool-skill check` and `tool-skill draft`
also use, so every crumbkit tool that reads the document reads it once, in
one way. The reader holds each command's path as its words
(`CommandPath`) and decides once whether each argument is a flag, whose name
starts with `-`, or a positional argument (`ArgumentKind`). It refuses a
document whose component is not the tool's: the first word of the paths, or
the second word of a path for a tool that runs below another program, such
as `crumbkit` in `cargo crumbkit` (ADR-0079), spelled as a document
component. cargo crumbkit's `crumbkit::tool::no_commands_list` failure names
the reason that the reader gave.

Why: ADR-0044, ADR-0079, ADR-0264.

## Writing and checking the reference

`cargo crumbkit docs --bin <NAME>` builds the binary as `weigh` does, runs it
with a cleared environment and fresh XDG directories, and writes the
reference to `docs/commands.md` in the binary's package, or to
`--out <FILE>`. It prints the `crumbkit/docs/v1` document, which names the
file and the number of commands. Its failures share the `crumbkit::tool::*`
codes of building and running the binary with `weigh`
([help weight](weight.md)), and add `crumbkit::docs::unrenderable` and
`crumbkit::docs::write_failed`.

crumbkit-test's `check_command_reference` runs the binary's `commands list`
in the same way, renders the reference and compares it with the checked-in
file. `SNAPSHOTS=overwrite` writes the file, as it does for every golden file
([golden files](../checks/golden-files.md)). A tool that checks in its
reference adds this test, so CI fails on a stale reference. The shelf
example checks in `examples/shelf/docs/commands.md`. A cargo subcommand's
commands sit under its name, so it has its own test:
`crates/cargo-crumbkit/tests/reference.rs`.

Why: ADR-0044, ADR-0033, ADR-0004.
