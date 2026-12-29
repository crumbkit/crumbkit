# ADR-0292. crumbkit-usage holds the help examples of the usage log commands

- Date: 2026-12-25
- Status: accepted

## Context

shelf, trew and starmap each wrote the same help examples for
`self usage`, `self figures list`, `self runs list` and `self runs export`,
so an edit to one copy left the others behind.

## Decision

- crumbkit-usage exports four constants of type
  `&'static [crumbkit::help::Example]`: `SELF_USAGE_EXAMPLES`,
  `SELF_FIGURES_LIST_EXAMPLES`, `SELF_RUNS_LIST_EXAMPLES` and
  `SELF_RUNS_EXPORT_EXAMPLES`. They hold the seven examples that shelf
  printed, with its words and descriptions.
- An `Example` holds only the words after the leaf's path, so a tool gives
  its own path through `Leaf::new` or `self_usage_leaf!` and chains
  `.examples(SELF_USAGE_EXAMPLES)` on the leaf. `.examples` replaces the
  leaf's list, so a tool that wants another example passes its own whole
  slice.
- `self_usage_leaf!` adds no examples by default.
- shelf takes the constants for `self usage`, `self runs list` and
  `self runs export`. Its `self figures list` keeps its own list, because
  that list also shows the `--log` example.

## Consequences

A change to one of the texts changes the help of every tool that takes the
constant, on upgrade. A test pins the seven texts, so such a change is
deliberate, and its changelog entry names the text. trew and starmap print
a subset of the examples today, so their help pages gain lines when they
take the constants.

Considered: a mount macro like crumbkit-skills' `INSTALL_EXAMPLES`, which
exists because those texts name the tool. These texts name no tool, so
plain constants are enough. A default list in `self_usage_leaf!` was also
considered; it would change the help of a tool that prints its examples
through clap's `after_help`.
