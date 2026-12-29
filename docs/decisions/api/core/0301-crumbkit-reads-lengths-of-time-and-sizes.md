# ADR-0301. crumbkit reads lengths of time and sizes

- Date: 2026-12-26
- Status: accepted

## Context

Several tools read a length of time from a flag or a configuration file,
and two read and print a size of disk space. Each wrote its own grammar.
One took whole numbers with `ms`, `s`, `m` or `h` and no space, one took
`w`, `d`, `h`, `m` or `s` with an optional space, and one took jiff's
friendly format, such as `1h 30m` or `2 hours`. A person who used one
tool's form in another was refused, and each tool's refusal text
differed.

## Decision

- `crumbkit::parse_duration(text)` reads jiff's friendly format, which
  takes every form the tools took and more, with days and weeks of 24
  hours each. A bare `0` is no time. Months, years and negative lengths
  are refused, because a tool's timeout or age has no calendar.
- `crumbkit::Size(u64)` parses with `FromStr` from a number and a unit,
  binary, short binary or decimal, with an optional space, and allows up
  to 9 decimals that round down to whole bytes, so `1.5GiB` is accepted.
  It prints one decimal in the largest binary unit, rounded to the
  nearest tenth, and its `Shown` JSON form is the number of bytes.
- A refusal of either is one `String` with examples of the grammar, so
  it fits clap's value parsers, and it never repeats the text, so the
  caller shows the text in its own way.
- crumbkit already depends on jiff, so no crate joins the lock.

## Consequences

Each tool takes the wider grammar when it adopts these, and its refusal
text changes to the shared message; each tool keeps its own refusal code.
A size with a fraction of a byte rounds down without notice, and a bare
number with no unit is refused. A length past jiff's range of about
19,998 years in a unit is refused. A tool that
prints a size in a short form, such as `5G`, keeps its own printer.

Considered: a typed error, which every tool would turn back into a
string for clap; and keeping each tool's grammar, which leaves a person
to learn three.
