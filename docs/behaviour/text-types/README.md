# Text types

This page covers the crumbkit-value crate, whose `text_type!` macro writes
the conversions of a text type that only a check builds. The rustdoc of
[`text_type!`](../../../crates/crumbkit-value/src/lib.rs) describes the
macro.

## The crumbkit-value crate

The crate depends on no other crate and holds only the macro, which writes
code that uses the standard library alone.

Why: ADR-0298.

## What the macro writes

`text_type!(Type, Error, check)` takes a tuple struct `Type(String)`, the
type of the check's error and a check of type
`fn(&str) -> Result<(), Error>`. It writes:

- `as_str(&self) -> &str`, with the visibility written before `Type`, and
  private when none is written. A private or crate-visible accessor that
  nothing calls draws the `dead_code` warning;
- `TryFrom<String>`, `TryFrom<&str>` and `FromStr`, which run the check and
  return its error unchanged, so the type's error text stays the caller's;
- `From<Type> for String`;
- `Display`, which writes the text.

The caller keeps the struct, its derives, its serde attributes, the check
and the error type. With `#[serde(try_from = "String", into = "String")]`,
JSON input passes the same check. The macro is called in the module that
defines the struct, because the impls read and build its private field.

Why: ADR-0298.
