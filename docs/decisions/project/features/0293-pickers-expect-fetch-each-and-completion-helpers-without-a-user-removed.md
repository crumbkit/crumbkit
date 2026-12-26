# ADR-0293. Pickers, `Expect`, `fetch_each` and the completion helpers without a user removed

- Date: 2026-12-26
- Status: accepted
- Supersedes: ADR-0043, apart from `NoInput` and who can answer a question, and ADR-0047, ADR-0048, ADR-0056 and ADR-0218, which it amends
- Missed: ADR-0043, ADR-0047 and ADR-0218 each added a public feature for a need that no tool had yet, and none of them asked whether a second repository would use it.

## Context

ADR-0287 says that crumbkit adds a feature only when two repositories need
it. A search of every repository that depends on crumbkit found no user of
these public items:

- the pickers: the `crumbkit::pick` module (`Picker`, `Menu`, `Question`,
  `Answer`, `Choice`, `Choices` and `from_rows`), `Tool::picker`,
  `Tool::get_picker`, `Leaf::choices`, `Leaf::get_choices` and
  `events::Observer::picked`;
- `Expect`, the `--expect <VERSION>` flag, and crumbkit-test's
  `Rule::Expect` (`effects/expect`) and `Rule::ExpectFlag`
  (`effects/expect-flag`). One tool names `Rule::ExpectFlag` only to opt its
  own `--expect` out of the rule;
- `fetch_each`;
- `complete_to`, `complete_with`, `complete_with_words` and
  `declare_completion_variable`. Every tool calls `complete` alone.

Each item still costs code, tests, documentation and a promise of
compatibility. The pickers alone were about 1,600 lines with their tests.

## Decision

- The pickers are removed. A command line that leaves out a required argument
  is always refused, as clap refuses it. `NoInput` stays at
  `crumbkit::NoInput`, and `--no-input` keeps its meaning for
  `Run::confirm`. `Printed::Failure`, which only a picker's failed source
  printed, is removed with them.
- `Expect` and crumbkit-test's `Rule::Expect` and `Rule::ExpectFlag` are
  removed. `check_effects` no longer asks a replacing leaf for `--expect`,
  and a tool's own `--expect` needs no opt-out. `Effects::replacing` and the
  `version::conflict` code stay. Help prints `Writes: replaces existing
  data.` and says nothing about a version check, because crumbkit cannot
  know whether a tool has one, and `commands list` keeps the `expect` field of
  `writes`, always `false`, so the row keeps its `v1` id.
- `fetch_each` is removed. A tool that looks up one key per call pushes each
  result into its `Batch`.
- `complete_to`, `complete_with`, `complete_with_words` and
  `declare_completion_variable` are private. `complete` is unchanged, and its
  completion variable is always `COMPLETE`.
- The usage log's schema keeps the `picked` field, so lines that an older
  crumbkit wrote still validate. crumbkit no longer writes it.

## Consequences

A tool that names a removed item fails to compile when it upgrades, and the
changelog names each item. A tool that opted out of `Rule::ExpectFlag`
deletes the opt-out and regenerates its opt-out report. The example tools
lose their menus, and reading's `entries set` no longer takes `--expect`.

The items can be restored from git history. A tool that needs one again
brings it back through a new record, with a second repository that uses it.

Considered: deprecating the items for one release, which no user needs;
hiding them with `#[doc(hidden)]`, which keeps their cost in the code and the
tests; publishing the removal in a release of its own, which would give each
dependent repository an upgrade with no change in behaviour.
