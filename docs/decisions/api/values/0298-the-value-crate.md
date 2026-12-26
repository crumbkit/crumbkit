# ADR-0298. The value crate

- Date: 2026-12-26
- Status: accepted

## Context

Four crates in three public crumbverse repositories each hold a
`macro_rules!` macro that writes the same impls for a text type that only a
check builds: the text accessor, the checking conversions from `String` and
`&str`, the conversion back to `String`, and `Display`. The copies differ
in which impls they write and in whether the check takes the text by
reference, so one repository's types have `TryFrom<&str>` and another's
have `FromStr` and `TryFrom<String>` in its place.

## Decision

- A new published crate, crumbkit-value, holds one macro,
  `text_type!(Type, Error, check)`. It writes `as_str`, `TryFrom<String>`,
  `TryFrom<&str>`, `FromStr`, `From<Type> for String` and `Display`.
- The caller keeps the struct, its derives, its serde attributes, the check
  and the error type. The check has the type
  `fn(&str) -> Result<(), Error>`, and every conversion returns its error
  unchanged, so each type's error text stays exactly as it was.
- An optional visibility before `Type` gives `as_str` that visibility, so a
  crate-private type does not trip the `unreachable_pub` lint.
- The crate depends on no other crate, and the macro writes code that uses
  only the standard library, so a tool that does not use crumbkit can adopt
  it. It shares the workspace version (ADR-0012).
- No caller moves in this change.

## Consequences

A type that adopts the macro gains any of the six impls it lacked, such as
`FromStr` on a type that had only `TryFrom<&str>`. No impl is removed. A
type that needs a different impl, such as `Borrow<str>`, writes it beside
the macro. A private or crate-visible `as_str` that nothing calls draws
the `dead_code` warning. The first version of crumbkit-value is published
by hand before the change merges, because crates.io trusted publishing
cannot publish a crate's first version.

Considered: a derive macro, which needs a procedural macro crate and syn;
a macro that also defines the struct, which would take away the caller's
derives and attributes; a JSON Schema impl, which no type the macros build
carries today.
