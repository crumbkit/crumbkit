# ADR-0268. Line and paragraph separators are escaped

- Date: 2026-12-16
- Status: accepted
- Supersedes: ADR-0114, which it amends

## Context

Under ADR-0114, text output escapes each control character, Unicode general
category Cc, and each format character, category Cf. U+2028, the line
separator, and U+2029, the paragraph separator, are in categories Zl and Zp,
so they printed unchanged. Some terminals and viewers start a new line at
either one. A table cell or a failure can quote a name that another person
wrote, and a name that holds a separator could then look like a line that
the tool printed itself.

## Decision

- Wherever crumbkit escapes format characters in text output, it also escapes
  U+2028 and U+2029, as `\u{2028}` and `\u{2029}`.
- `Step::run` and `Recovery::program` treat the two characters as they treat
  a format character. A step with such an argument is left out, and such a
  recovery says that the suggested command is not available, in text and in
  JSON.
- Prose text, bytes and the strings of JSON output are unchanged.

## Consequences

`docs/behaviour/output/README.md` states the rule. Text that holds a
separator on purpose, such as text pasted from a web page, prints with the
escape. Categories Zl and Zp hold one character each, so the check names the
two characters, and the table of category Cf does not change.

Considered: adding the two characters to the table of format characters,
which would make the table's description untrue; and a dependency for
Unicode categories, which ADR-0003 weighs against two characters.
