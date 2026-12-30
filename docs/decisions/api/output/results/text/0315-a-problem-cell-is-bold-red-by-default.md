# ADR-0315. A problem cell is bold red by default

- Date: 2026-12-30
- Status: accepted
- Supersedes: ADR-0150, which it amends

## Context

`Row::cell_style` returned no style by default. A row type already names the
column that reports a problem in `Row::PROBLEM`, but it had to name the
same column again in `cell_style` to mark it at a terminal. No adopting tool
did, so a failed row looked like a healthy one in every tool.

## Decision

- In a row that reports a problem, the cell of the column that
  `Row::PROBLEM` names shows as `Style::Error` when `cell_style` returns
  `None` for it. A style that `cell_style` returns replaces it.
- The rules of ADR-0150 decide when the style shows. A pipe, `NO_COLOR` and
  `--json` get the same bytes as before.
- A warning cell stays plain, because bold red marks what fails the
  command.

The owner approved this default for every tool. It adds no option.

## Consequences

Each tool that declares `Row::PROBLEM` and prints with `finish` marks its
problems at its next upgrade, without a change of its own. A tool that
prints with `finish_to` marks them when its sink asks for styles with
`Sink::styled`, as for every cell style.

Considered: a default body of `cell_style` that returns the style, which a
row type that styles another column would lose; and a style for the whole
row, which hides the cell that says what is wrong.
