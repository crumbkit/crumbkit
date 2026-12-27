# ADR-0312. The default text of `schemas list` and `commands list` ends at its rows

- Date: 2026-12-27
- Status: accepted
- Supersedes: ADR-0310, which it amends
- Missed: ADR-0310 shortened these two lists to 20 rows but kept the lines that crumbkit prints after them, so a tool with more than 20 schemas or with 20 or more top-level groups still printed more than one screen.

## Context

ADR-0310 made `schemas list` print one id on each line and `commands list`
print one row for each top-level group, at most 20 rows with a count line.
crumbkit still printed its two-line `Next:` step after the ids and its
exit-codes note after the groups, and the note is often longer than 80
characters, so it takes two rows. A tool with 33 schemas printed 23 rows,
and a tool with exactly 20 groups printed 23 rows without leaving any group
out, so `check_screen` failed both commands in every such tool.

## Decision

- The default text of `schemas list` and `commands list` ends at its last
  row or at its count line. `schemas list` leaves out its `Next:` step and
  `commands list` leaves out its exit-codes note, whether or not rows were
  left out. The default text of `commands list` with a `PATH` prints one
  row for each command of the branch, at most 20 with a count line, and it
  leaves out the note too.
- `--all`, `--long`, `--fields` and a typed `--limit` print the step and
  the note as before. The JSON document of `schemas list` keeps the step
  under `next`, and JSON never held the note.

## Consequences

A reader of the default text of `schemas list` learns the `schemas show`
command from `--help` or `--long`, and a reader of the group table learns
the exit codes from `help exit-codes` or `commands list --all`.

Considered: excusing the two commands with `Rule::OneScreen` in each tool,
which leaves every such tool's default text longer than one screen.
