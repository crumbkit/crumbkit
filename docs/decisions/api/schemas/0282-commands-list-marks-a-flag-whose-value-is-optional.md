# ADR-0282. `commands list` marks a flag whose value is optional

- Date: 2026-12-23
- Status: accepted

## Context

clap lets a flag take a value that the caller may leave out, through
`num_args(0..=1)` and `default_missing_value`, and help shows such a flag
as `--stalled [<true|false>]`. The argument entries of `commands list`
gave the flag's `value_names` and nothing more, so a program could not
tell it from a flag that must get a value. `cargo crumbkit tool-skill
check` therefore reported a skill line such as `board workflow approved
--stalled` as "`--stalled` needs a value", though the tool accepts it.

## Decision

- An entry of `arguments` gains `value_optional: true` when the argument
  is a flag, takes a value, and its clap `num_args` allows no value. Every
  other entry has no `value_optional` key, so the rows of a tool without
  such a flag print the same bytes as before.
- Under ADR-0007 an optional new field keeps the
  `crumbkit/commands-list/v1` id. The field is optional in the document's
  schema and in the full schema, because the row leaves it out when it is
  false, as ADR-0168 does for `goals`.
- `tool-skill check` reads the field. A flag with it may stand alone, and
  takes the next word as its value only when that word does not start
  with `-`, as clap does.
- API-1 does not apply, because the change adds no `Document` option, `Row`
  constant, `Guide` setting or `Leaf` setting.

## Consequences

A program reads from one `commands list --json --full` run which flags may
be written alone. A tool built with an older crumbkit prints no
`value_optional`, so the check still requires a value for its optional
flags until the tool moves to a crumbkit with the field. The check still
misses a flag set with `require_equals`, which never takes the next word,
because the row does not say so.
