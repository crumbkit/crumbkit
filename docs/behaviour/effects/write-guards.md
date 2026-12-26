# Write guards

This page covers the guards of a write: a command that replaces data that
another caller may have changed, and a command that writes many items.
[`Effects`](../../../crates/crumbkit/src/help/effects.rs) describes the items
themselves.

## Declaring guards

An agent that retries a write, or that writes while another caller writes,
needs to know whether the command replaces data that another caller may have
changed, and what a failed write of many items leaves behind. A leaf declares
both on its `Effects`, beside the MCP properties
([effects](README.md#declaring-effects)).

- `Effects::replacing` is a constructor for a command that replaces existing
  data, such as one that sets a field or saves a whole file. It is
  destructive and not idempotent, because a second run can overwrite a change
  made between the two runs.
- `Effects::all_or_none` declares that a write of many items changes every
  item or none.
- `Effects::per_item` declares that a write of many items changes each item
  it can, reports a result for each, and exits with code 1 when any item
  fails. A read-only command writes nothing, so a `const` that calls either
  builder on `Effects::read_only` fails to compile.

Help prints a `Writes:` line after the `Effects:` line when a command
declares a guard, such as
`Writes: replaces existing data, without a version check; applies all items or none.`
`commands list` writes the guards under `writes` as an object with
`replaces`, `expect` and `items`, and writes `null` for a read-only command or
one without guards, so the row keeps its `v1` id. crumbkit offers no
`--expect` of its own, so `expect` is always `false`. The Markdown reference
prints the same line ([commands list](../help/commands-list.md),
[reference](../help/reference.md)).

A tool that checks a version before it writes keeps its own flag for it, and
a conflict can fail with the tool's `version::conflict` code
(`crumbkit::codes::VERSION_CONFLICT`).

Why: ADR-0047, ADR-0293.

## Checks

crumbkit-test's [`check_effects`](../../../crates/crumbkit-test/src/effects.rs)
enforces these rules:

- A leaf that writes, takes many values in a visible positional argument, and
  declares neither `all_or_none` nor `per_item` fails unless an opt-out from
  `Rule::Items` (`effects/items`) covers it. The check reads a positional
  argument as the items, because options with many values more often filter
  or describe the change.
- A `per_item` leaf whose document is not a `Batch`, a `Prose` or a stream
  fails, because those are the documents that report a failure for each item.
  `LeafDocument::shape` returns the document's `Shape` for this rule. This
  rule has no opt-out. A read-only leaf cannot declare how its items end,
  because that `const` fails to compile.

shelf's `books remove` declares `all_or_none`. reading's `entries set` and
each list's `edit` are replacing.

Why: ADR-0047, ADR-0036.
