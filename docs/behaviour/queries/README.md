# Queries

This page covers the crumbkit-query crate, which parses a search that a
person types. The rustdoc of [the crate](../../../crates/crumbkit-query/src/lib.rs)
describes each item.

## The syntax

- Whitespace separates parts, and every part must match.
- A part is an optional leading minus, then a phrase in quotes, a filter or
  a word that runs to the next whitespace.
- A filter is a field name of ASCII letters, digits and dashes that starts
  with a letter, a colon, and one or more values separated by commas, each
  plain or in quotes. A name that `Fields::named` does not find is an
  unknown filter.
- A part ends after a closing quote, so `"a"b` is two parts. The syntax has
  no escape, so a phrase or a quoted value cannot hold a quote.
- A search holds at most `MAX_CHARS`, 1,000, characters counted in Unicode
  scalar values. A longer search gives one `too_long` error whose span
  starts at the first character past the limit.

Why: ADR-0324.

## Errors

`parse` returns every error in the order of the text, at most one for each
part, and no query. The codes are `unknown_field`, `unclosed_quote`,
`empty_value`, `empty_phrase`, `nothing_to_exclude` and `too_long`, and
`ErrorCode::Tool` carries a tool's own code. Each error's sentence says how
to fix it:

- An unknown filter within two edits of one of the tool's filters suggests
  it. Any other names the tool's filters, and one of the filters that later
  versions add says it is not there yet.
- An empty value uses the field's `needs()` hint, as in
  `from needs a person, such as from:me.`, or names the filter when the
  tool gives no hint.

Why: ADR-0324.

## The canonical text and the case file

A query's `Display` joins the parts with one space, prints field names in
lower case, and quotes a value only when it holds whitespace or a comma or
starts with a quote. Printing a query and parsing the text again gives the
same parts. `cases/search-cases.json` holds the inputs that every parser
of the syntax must agree on, and `CASES` gives its text.

Why: ADR-0324.
