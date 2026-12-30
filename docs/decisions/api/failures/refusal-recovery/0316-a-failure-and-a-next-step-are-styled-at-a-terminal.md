# ADR-0316. A failure and a next step are styled at a terminal

- Date: 2026-12-30
- Status: accepted
- Supersedes: ADR-0131 and ADR-0049, which it amends

## Context

A refusal carried clap's styles at a terminal (ADR-0131) and a table's cells
carried their row type's (ADR-0150), while a failure and a `Next:` line
printed plain. A failure prints up to six lines, and the two that a person
acts on, the message and the command that repairs it, looked like the code
and the causes beside them. A person who typed a wrong flag saw a red
`error:` label, and a person whose command failed saw a plain one. The owner
approved mockups of the styles below.

## Decision

- In a failure's text, the `error:` label is bold red, each command between
  backticks on a `help:` line is bold, and the `code:` line is dim. The
  message, the key, the causes, the labels and the url stay plain.
- Under a `Next:` line, each command is bold. The sentence and every other
  note stay plain.
- The styles are those of `Style::Error`, `Style::Emphasis` and
  `Style::Dim`, which crumbkit writes itself, so they need no `color`
  feature. A refusal keeps clap's styles and needs the feature.
- clap answers `ColorChoice::Never` for every command when it is built
  without `color`. That answer no longer turns these styles off, nor the
  cell styles of ADR-0150, which stayed plain in such a build.
- `Sink::styled_errors` asks for these styles too. A sink from
  `Sink::standard` whose caller has not called it decides once, when
  `finish`, `finish_to`, `stream`, `stream_to`, `Run::fail` or
  `Run::print_failure` prints to it, by the rule that styles a refusal
  (ADR-0133). A refusal that one of them prints therefore carries clap's
  styles as well.
- A `help:` line with an odd number of backticks prints plain, because its
  backticks pair no command.
- The text without its escape codes is the text that a pipe receives, and
  OUTPUT-1 lists the styles among its exceptions.

## Consequences

A person finds the failure's message and the command to run at a glance. An
agent and a golden file read the same bytes as before, unless
`CLICOLOR_FORCE` is set, which now also styles a failure and a `Next:` line
at a pipe. A tool that already calls `Sink::styled_errors(true)` receives
styled failures and `Next:` lines. shelf's pseudo-terminal test removes the
escape codes from standard error before it compares each example, and
compares the bytes exactly under `NO_COLOR`.

Considered: a second setter beside `Sink::styled_errors`, which would let a
tool style its refusals and leave its failures plain, and no tool asks for
that; styling the name of the thing that failed inside the message, which
crumbkit cannot find in a `Display`; requiring the `color` feature, which
would leave a default build plain.
