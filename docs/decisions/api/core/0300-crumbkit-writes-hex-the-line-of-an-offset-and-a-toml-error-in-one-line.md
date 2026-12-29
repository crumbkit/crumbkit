# ADR-0300. crumbkit writes hex, the line of an offset and a TOML error in one line

- Date: 2026-12-26
- Status: accepted

## Context

Several tools built on crumbkit wrote the same three small helpers: bytes as
lowercase hex for an id or a nonce, the line that a parser's byte offset
falls on, and a toml parse error turned into one line with its line and
column, because toml's own `Display` spreads over several lines with an
excerpt of the file. The copies differed at the edges: one counted every
newline for an offset past the end and another returned line 1, and one
counted the column in bytes. crumbkit-usage held a hex copy too.

## Decision

- `crumbkit::hex(bytes)` returns two lowercase digits for each byte.
- `crumbkit::line_of(text, offset)` returns one more than the number of
  newlines in the bytes before `offset`. An offset inside a character or
  past the end counts the newlines before it, so it never panics and
  gives a parser's span its line.
- `crumbkit::toml_problem(text, error)`, behind a `toml` feature that is
  off by default, returns a `TomlProblem` with public fields: the message
  with each run of whitespace as one space, and the line and the column,
  in characters, where the error's span starts, or no position when toml
  gives none. Its `Display` is `<message> at line <line> column <column>`.
  `TomlProblem` is `#[non_exhaustive]`, so a field can be added.
- The feature turns on toml's `parse` feature, which crumbkit's workspace
  already builds for crumbkit-aliases, so no crate joins the lock.
- crumbkit-usage writes its trace ids with `crumbkit::hex`.

## Consequences

A tool drops its copies and gets the same edges as every other tool.
toml's message can quote part of the text, such as a value that does not
parse, and the rustdoc says so, so a tool that parses a file that may hold
a secret does not show the message. The feature puts toml's major version
into crumbkit's API, as `toml::de::Error` is a parameter.

Considered: returning the line and column alone and leaving the message
to each tool, which leaves each tool to collapse the whitespace itself;
and a `String` in place of `TomlProblem`, which a tool that reports the
line in its own failure field would have to parse back.
