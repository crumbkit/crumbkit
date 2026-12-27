# ADR-0310. A command prints one screen, and a list counts what it leaves out

- Date: 2026-12-27
- Status: accepted
- Supersedes: ADR-0050, ADR-0130 and ADR-0210, which it amends

## Context

In the example goldens of the tools that adopt crumbkit, 61 commands across
18 tools printed more than one screen of default text, and 52 of them were
crumbkit's own built-ins. Agents make almost every run of these tools, so a
long text fills their context, and a person at an 80 by 24 terminal scrolls
back to read its start. The old footer, such as `Showing 25 of 26 commands.
--all shows every one.`, named the flag and not the command, so a reader
had to rebuild the command line to see the rest.

## Decision

- One screen is 22 rows of 80 columns, because the typed command line and
  the next prompt take two of 24. A line takes its characters, without
  colour codes, divided by 80 and rounded up, and at least one row.
- When the caller typed neither `--limit` nor `--all`, a listing's text
  prints at most 20 rows, or the page's own default when that is smaller.
  `Page` keeps its default of 25, and `--json` keeps every row of the page.
  The help of `--limit` says so.
- The count line replaces the footer in every tool and stays on standard
  error, directly after the last row: ``<shown> of <total> <noun>;
  `<command> --all` prints every one``. A capped or uncounted listing
  writes the forms that the listings behaviour page gives. The command is
  the caller's own, with `--all` in place of any `--limit`, and a word that
  a message would not quote prints as `(not quoted)`. The line no longer
  names the bound of `--limit`, and `Listing::bounded` no longer changes
  the listing.
- `schemas list` prints one id on each line in its compact text. `commands
  list` prints one row for each top-level group with the number of
  commands under it; `--all`, a typed `--limit` or a `PATH` prints one row
  for each command. The group table adds no public feature.
- crumbkit-test's `check_screen` fails an example whose default text passes
  one screen and a list that leaves rows out without the count line.
  `Rule::OneScreen` excuses a command, and crumbkit's own document printers
  are excused without one.

## Consequences

Every tool's goldens that show a footer, a `--limit` help line, `schemas
list` or `commands list` change with this release, and a tool whose suite
runs `Check::Screen` fails until its long commands shorten their text or
declare an opt-out.

Considered: a default `--limit` of 20, which changes the rows of `--json`;
the count line on standard output, which breaks a pipe into `wc` or `jq`;
and a terminal of the caller's own size, which a test cannot measure.
