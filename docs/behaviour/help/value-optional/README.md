# The value_optional field

This page covers `value_optional` in an entry of `arguments` in a
`commands list` row ([commands list](../commands-list.md)).

The field is `true` for a flag that takes a value and may be written without
one, because its clap `num_args` allows no value, as in
`num_args(0..=1)` with `default_missing_value("true")`. Help shows such a
flag as `--stalled [<true|false>]`. Every other entry has no
`value_optional` key, so the rows of a tool without such a flag print the
same bytes as before the field.

`cargo crumbkit tool-skill check` reads the field. A flag with it may stand
alone in a skill's command line, and takes the next word as its value only
when that word does not start with `-`, as clap does
([skill check](../skill-check/README.md)).

## Older documents

`commands-list-v1` took the field without a version bump, because readers
ignore fields they do not know (ADR-0282). A document from an older
crumbkit lacks the field, and a reader treats it as `false`.
