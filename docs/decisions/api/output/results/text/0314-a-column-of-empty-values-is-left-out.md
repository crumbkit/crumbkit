# ADR-0314. A column of empty values is left out of the text table

- Date: 2026-12-30
- Status: amended by ADR-0318
- Supersedes: ADR-0119, which it amends

## Context

ADR-0119 left out a column whose field is `null` or missing in every shown
row. A tool also says "nothing" with an empty string, an empty list or an
empty map. mxv's `list` printed the headers `PROBLEM` and `REPAIR` over blank
cells when no workspace had a problem, and its `new` printed `[]` and `{}`
under two headers. Those columns took width from the cells that said
something.

## Decision

- The text table also leaves out a column whose field is `""`, `[]` or `{}`
  in every shown row. A column may mix them with `null` and missing fields.
- `false` and `0` are answers, so they keep their column.
- A column that one shown row fills prints every cell as before.
- When the shown rows fill no column at all, every column prints, so the
  text still has its headers. ADR-0119 printed blank lines for such rows.
- `--fields`, `--json` and a stream are unchanged, as ADR-0119 says.

The owner approved this default for every tool. It adds no option.

## Consequences

A tool's text can lose a column at its next upgrade, and a golden file of
that text then changes. An agent that reads such a field in every run reads
it from `--json`, or names it in `--fields`.

Considered: asking each tool to print `null` in place of an empty value,
which changes its JSON; and an option for the row type, which every tool
would have to set to get the better table.
