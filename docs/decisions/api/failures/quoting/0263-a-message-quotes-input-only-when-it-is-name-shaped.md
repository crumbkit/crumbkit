# ADR-0263. A message quotes input only when it is name-shaped

- Date: 2026-12-02
- Status: accepted

## Context

A refusal that quotes the text it refuses can print a secret, because a
person can write an `op://` reference, a URL with a password or a token where
a name belongs. One crumbkit tool found eight medium security findings of
this kind in one week. That tool wrote its own quoting type, which each
message had to remember to call, and other crumbkit tools kept the rule by
hand. crumbkit had no type for it.

## Decision

- `crumbkit::Quoted` and `crumbkit::QuotedPath` are built only by
  `Quoted::new(&str)` and `QuotedPath::new(&Path)`, and need no feature.
- `Display` prints the text in backticks when it is name-shaped and the words
  `(not quoted)` otherwise. Name-shaped text holds 1 to 32 bytes that are all
  lowercase ASCII letters, digits, `-`, `_` and `.`, or all uppercase ASCII
  letters, digits and `_`. A path prints when it holds at most 104 bytes, the
  bound of a Unix socket path on macOS, and each of its names is name-shaped.
- The type prints the whole text or none of it. It does not truncate, escape
  or mask text and print the rest.
- `Debug` prints what `Display` prints. Both types implement `Shown`, whose
  JSON form is the text when it prints and `null` otherwise, so a failure's
  fields follow the same rule as its message. `is_quotable` reports whether
  the text prints.
- A checking constructor's error holds no part of its input, and a parsed
  name type whose rule admits no more than name-shaped text may print itself.

## Consequences

The rule withholds every control character and every text with a `:`, `/`
in a name, `@`, `?`, `#` or a space, so no secret reference and no URL with
user information prints, and it withholds mixed-case and longer tokens. A
token of at most 32 bytes in one case, such as a lowercase hex key, still
prints, and the rustdoc says so. The tool that wrote its own type can adopt
this one without changing a message that it already quotes, because the rule
is the same. No existing crumbkit message changes.

Considered: a rule that caps the length, escapes control characters and
masks substrings shaped like credentials, which prints a password that has no
known shape; two constructors with a strict and a loose rule, because a
caller would choose the looser one; a new small crate, because `Shown` and
the failure docs live in `crumbkit` and every adopter already depends on it.
