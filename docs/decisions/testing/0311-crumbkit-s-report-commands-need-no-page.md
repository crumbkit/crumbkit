# ADR-0311. crumbkit's report commands need no Page, and a command that reports on what the caller named takes an opt-out

- Date: 2026-12-27
- Status: accepted
- Supersedes: ADR-0310, which it amends
- Missed: ADR-0310 would fail every listing without `Page`, and it did not account for crumbkit's own `skills install`, `skills check`, `completion install` and `completion check` being such listings, so every tool's suite would fail on commands that the tool did not write.

## Context

`check_screen`, which ADR-0310 introduced, fails a listing whose command
does not take `Page`. crumbkit's own `skills install`, `skills check`, `completion
install` and `completion check` are listings without `Page`, and every
tool has them, so every tool's suite that runs `Check::Screen` would fail on
four commands that the tool did not write. Each of the four reports what it
did or found, in one row for each shell or for each skill and skills
folder. A tool's own `books remove`, which prints one row for each id that
the caller typed, would fail in the same way as a list without a total.

## Decision

- `check_screen` does not ask crumbkit's `skills install`, `skills
  check`, `completion install` and `completion check` for `Page`,
  because each reports what it did or found in one row for each shell or
  for each skill and skills folder, and the tool's own shells and skills
  bound those rows. The check still fails their examples that print more
  than 22 rows, which it does not do for the document printers.
- A tool's command that reports on what the caller named, such as one row
  for each id typed, takes a `Rule::OneScreen` opt-out whose reason says
  that the caller's words bound its rows. It stays a list and need not
  become a `Listing`.
- crumbkit-usage's `self usage` takes `Page`, as `self figures list` and
  `self runs list` do, because it prints one row for each pattern that it
  reports, and a tool with many commands has more rows than one screen
  holds.
- A `Rule::Examples` opt-out skips only the examples that it names. The
  list and `Page` checks still run on that command.

## Consequences

A tool's suite needs no opt-out for crumbkit's document printers or its
four report commands. crumbkit-usage's `self usage` takes `Page`, and its
examples read an empty usage log in the check's runs and leave no rows
out, so a tool passes only when a `Rule::Examples` opt-out skips them, as
it does for `self figures list` and `self runs list`. A tool with a command that reports on the ids the
caller typed declares one opt-out for it. `self usage --json` prints the
first 25 rows unless the caller types `--all`, so a reader of the JSON that
wants every row passes `--all`.

Considered: crumbkit's `Page` on the four built-in commands, which changes
their flags; four opt-outs in every tool; a `Listing` for a command that
reports on what the caller named; and an excuse for `self usage`, whose
`--since` does not bound its rows.
