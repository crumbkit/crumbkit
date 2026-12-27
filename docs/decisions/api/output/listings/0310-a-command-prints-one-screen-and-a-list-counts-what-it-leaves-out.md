# ADR-0310. A command prints one screen, and a list counts what it leaves out

- Date: 2026-12-27
- Status: accepted
- Supersedes: ADR-0050, ADR-0130 and ADR-0210, which it amends

## Context

In the example goldens of the tools that adopt crumbkit, 61 commands across
18 tools printed more than one screen of default text, and 52 of them were
crumbkit's own `commands list`, `schemas list`, `schemas show`, `skills
print` and `completion print`. A real board listed 439 rows of open changes
at a terminal. Agents make almost every run of these tools, so a long text
fills their context, and a person at an 80 by 24 terminal scrolls back to
read its start.

A listing that leaves rows out printed a footer such as `Showing 25 of 26
commands. --all shows every one.` The footer named the flag and not the
command, so a reader had to rebuild the command line to see the rest, and
it named the bound of `--limit`, which the help also names.

## Decision

- One screen is 24 rows of 80 columns, of which a command may use 22,
  because the typed command line and the next prompt take two. Each line
  counts its characters, without colour codes, divided by 80 and rounded
  up, and at least one row, over standard output and standard error
  together.
- When the caller typed neither `--limit` nor `--all`, the text of a
  listing prints at most 20 rows, or the page's own default when that is
  smaller. `Page` keeps its default of 25, and `--json` keeps every row of
  the page, so a script that reads JSON sees the rows it saw before. The
  help of `--limit` says so.
- The count line replaces the footer in every tool and stays on standard
  error, directly after the last row: ``<shown> of <total> <noun>;
  `<command> --all` prints every one``. A capped source writes ``20 of at
  least 100 records; `<command> --all` prints 100 of them``, or `100
  records, and more match` when the text shows every row that the tool
  read, and an uncounted listing writes ``4 books, and more match;
  `<command> --all` prints every one``. The command is the caller's own,
  with `--all` in place of any `--limit`, and a word that a message would
  not quote prints as `(not quoted)`. The line no longer names the bound
  of `--limit`, and `Listing::bounded` no longer changes the listing.
- `schemas list` prints one id on each line by default, and `--long` prints
  the table. `commands list` prints one row for each top-level group with
  the number of commands under it, at most 20 groups and then a line that
  counts the groups and names `commands list --all`; `--all`, a typed
  `--limit` or a `PATH` prints one row for each command, as before. The
  group table belongs to this one built-in and adds no public feature.
- crumbkit-test's `check_screen`, `Check::Screen` in the convention suite,
  fails an example whose default text passes one screen and a list that
  leaves rows out without the count line. `Rule::OneScreen` excuses a
  command that prints a named document or a full-screen view, and
  crumbkit's own `schemas show`, `skills print` and `completion print` are
  excused without one.

## Consequences

Every tool's goldens that show a footer, a `--limit` help line, a `schemas
list` or a `commands list` change with the crumbkit release that carries
this, and a tool whose suite runs `Check::Screen` fails until its long
commands shorten their default text or declare an opt-out.
`docs/behaviour/output/listings/README.md` describes the current behaviour.

Considered: a default `--limit` of 20, which changes the rows of `--json`;
the count line on standard output, which breaks a pipe into `wc` or `jq`;
a count line that names only `--all`, which leaves the caller to rebuild
the command; a terminal of the caller's own size, which a test cannot
measure; a check that reads list commands by their names, which misses a
list that a tool names otherwise.
