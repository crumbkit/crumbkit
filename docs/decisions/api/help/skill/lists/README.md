# ADR-0319. Skill draft writes the paragraph about commands list and schemas list

- Date: 2026-12-30
- Status: accepted

## Context

Most crumbkit tools describe `commands list` and `schemas list` in their
skill or README in one hand-written paragraph. When crumbkit 0.9.4 made
both commands print one screen by default, six pull requests in six
repositories corrected that paragraph by hand, each after the release that
made it wrong. Nothing failed while the text was stale.

## Decision

- `cargo crumbkit tool-skill draft` writes a fourth generated section,
  `lists`, between `<!-- crumbkit:generated lists -->` and
  `<!-- /crumbkit:generated lists -->` in the file that `--skill` names,
  which may be a README as well as a skill. The section is one paragraph.
- The command tree gives the whole command line of `commands list`, below
  the tool's help root when it has one, whether `schemas list` and
  `schemas show` exist, and the default of `schemas list --limit`. A
  sentence about a command that the tool lacks is left out.
- What the commands print without flags is library behaviour that the tree
  does not state, so cargo-crumbkit holds the wording. The row count comes
  from `crumbkit::TEXT_ROWS`, which crumbkit now exports, and for
  `schemas list` from the smaller of it and the page size.
- cargo-crumbkit records the oldest crumbkit release that its wording
  describes, `LISTS_OLDEST`. A unit test holds the wording beside that
  constant, so a change of the wording or of `TEXT_ROWS` that leaves the
  constant alone fails.
- When the file marks `lists`, the draft reads the crumbkit release that
  the binary's package depends on directly, from the resolve graph of
  `cargo metadata --format-version 1`, by the dependency's package name.
  A release older than `LISTS_OLDEST` or newer than cargo-crumbkit itself
  fails with `crumbkit::skill::version_skew`, naming both ends of the
  range. A release that cannot be found fails with
  `crumbkit::skill::version_unknown`. A file without the markers runs no
  `cargo metadata`.
- The `crumbkit/tool-skill-draft/v1` document gains the section value
  `lists`, an intended break under ADR-0283 with its dated entry in
  `crates/cargo-crumbkit/tests/released-breaks.json`.
- The skeleton of a new skill file has no `lists` section. Deleted markers
  are reported as `unmarked`, as for the other sections.

## Consequences

An app that wraps its paragraph in the markers and runs
`tool-skill draft --check` in CI fails a crumbkit bump that changes a
default until the same change redrafts the paragraph. An app whose lock
moves to a crumbkit newer than its CI's cargo-crumbkit also fails, with
`version_skew`, until the CI pin moves. A cargo-crumbkit older than this
release ignores the `lists` markers, so its `--check` checks nothing there.
cargo-crumbkit's own skill carries the section.

Considered: reading the defaults from the tool at run time by running each
command without flags, which needs a tool with more than 20 groups and
documents to show the cap; describing the defaults in the tree, which
would add a field to every tool's `commands list` document for one
paragraph; requiring the app's crumbkit and cargo-crumbkit to share one
minor release, which fails every app between a crumbkit release and the
CI pin's move even when the wording has not changed.
