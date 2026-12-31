# View flags

This page is part of [Output](../README.md).

The view flags are `--fields`, `--long` and `--full`, and like every
[`Run`](../../../../crates/crumbkit/src/output.rs) flag they are global.
Each flag's help, and that of `--json`, names what prints without it. A
leaf with a document offers only the view flags that its document can use:

- rows offer `--fields`, offer `--long` when the row type has long or text
  columns, the document [lists only problem rows](../listing-rows/README.md#a-listing-that-lists-only-its-problem-rows)
  or it declares a [long note](../listing-rows/README.md#a-note-for---long),
  and offer `--full` when the document has the envelope;
- a headed batch offers `--fields`, which `parse` refuses without `--json`,
  and offers neither `--long` nor `--full`;
- rows whose type sets `Row::WHOLE` offer no `--full`, and offer neither
  `--fields` nor `--long` when the row type has no columns;
- prose and bytes offer none of the three.

crumbkit accepts `--long` or `--full` with `--json` when the JSON already
holds the whole result, and [prints a note](../shapes/README.md#rows-printed-whole).

The document's schema matches the JSON of `--json`, `--json --long` and
`--json --full`, and matches a `--fields` selection only when the selection
names every column in `Row::COLUMNS` ([schemas](../../schemas/versions.md#versions)).

A leaf without a document offers all three, because crumbkit cannot tell
what its command prints, and a leaf that
[prints no result](../shapes/README.md#a-command-that-prints-no-result)
offers none. `--fields` cannot be used with `--long` or
`--full`, and `--full` needs `--json`, on every command. crumbkit refuses
each of these as a refused command line whose hint names the flag
to add or drop or the valid fields. The four flags are
parsed once into one view, a text table or JSON rows with a selection of
fields, which never holds two flags that cannot work together. Three checks apply the rules:

- `parse` refuses, before the handler runs, a view flag that the leaf does
  not offer, two flags that cannot work together, and a
  `--fields` name that the row type of the leaf's document lacks, in that
  order. It also leaves an unoffered view flag out of the leaf's help. On
  a leaf without a document that prints a result, `parse` refuses only the pairs.
- `Run::new` refuses the pairs for a tool that parses with clap alone
  or builds its own `ViewFlags`, before the handler runs. It prints the
  refusal and returns the `Stop` of a refused command line, as `parse`
  does.
- When the handler returns a result, `finish` refuses by the document it
  was given: an unoffered view flag and an unknown `--fields` name.
  `stream` refuses by its document in the same way when it opens. When
  the handler returns a failure, `finish` checks nothing and prints the
  failure with its own code, as text or as a failure document with
  `--json`. A tool may finish an early failure in another document than
  its leaf declares, so the document given to `finish` says nothing
  about the flags.

A tool that parses with clap alone, a tool that builds its own
`ViewFlags`, and a leaf without a document get no check of the document
from `parse`. For them, `finish` or `stream` refuses an unoffered view
flag and an unknown `--fields` name after the handler has run, and a
failed run prints its failure even when a view flag
would not suit the command's result.

A tool that defines the view flags in its own parser cannot also flatten
`ViewFlags`, because clap refuses two arguments with one name. It builds
`ViewFlags` with `ViewFlags::new().json(..).fields(..)`, `.long(..)` and
`.full(..)`, passes them to `Run::new`, which refuses the pairs, and
`finish` and `stream` check the built flags against the result as they
check parsed ones. `parse` reads a view flag
by its argument id, so the tool's own arguments get the refusals before
the handler runs, and an unoffered flag leaves the leaf's help, only when
their ids are those of `ViewFlags`, such as `crumbkit_json`
([parsing](../../parsing/README.md)).

On a command that changes something and whose leaf declares no document,
an agent may repeat a write that already happened, because the refusal
comes after the handler has run. crumbkit-test's `check_help` therefore
fails a leaf whose effects change something, whose command takes a view
flag and that declares neither a document nor `Leaf::prints_no_result`
([help checks](../../help/checks.md)).
A command takes a view flag when it declares an argument with one of
those ids, or a command above it declares one global. A leaf whose
command takes no view flag needs no document, because no caller can type
a view flag that crumbkit would refuse after the change. A tool that
prints its own output for a leaf that the rule covers opts out of
`help/document` until the output moves onto crumbkit's documents, and
the tool's own output then decides what a view flag does
([opt-outs](../../adoption/opt-outs.md)). A leaf that passes
on a program's exit code needs no document, because crumbkit-child's
`hand_over` refuses `--json` and `--fields` before the program starts
([child processes](../child-processes.md)).

Why: ADR-0016, ADR-0024, ADR-0065, ADR-0082, ADR-0093, ADR-0105, ADR-0110, ADR-0115, ADR-0143, ADR-0149, ADR-0208.
