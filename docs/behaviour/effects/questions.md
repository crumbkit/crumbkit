# Questions and `--no-input`

`Run::confirm` asks a person a question before a destructive command runs
([effects](README.md#confirmation)). This page says who can answer it and how
a caller turns questions off. A missing required argument is always refused,
because crumbkit asks no question for it.

## Who can answer

A person can answer when standard input and standard error are both terminals
and no agent is detected. [`crumbkit::agent::detect`](../../../crates/crumbkit/src/agent.rs)
is the one detection: it detects an agent with is-ai-agent, which reads the
`AGENT` and `AI_AGENT` variables and the variables that individual agents set.
`Sink::standard_with_input` makes that decision, and it runs only when a
question is about to be asked. The usage log calls the same function for its
`caller` field, and a tool that needs to know which agent runs it calls it
too. A person typing in a terminal that an agent started inherits the
agent's variables and gets no question. A tool whose tool record turns [terminal
detection](../output/terminal.md) off never asks.

Why: ADR-0043, ADR-0049, ADR-0267.

## Turning questions off

[`NoInput`](../../../crates/crumbkit/src/no_input.rs) adds a global
`--no-input` flag that a tool flattens at its root, as it flattens `Yes`.
With `--no-input`, `confirm` fails with `<tool>::confirmation::needs_yes`
without asking. crumbkit finds the flag by its argument id, so a tool can
rename it with `Command::mut_arg` and then opts out of `Rule::NoInput`,
because that rule gives `--no-input` one name in every tool.

crumbkit-test's `check_effects` fails a tool that can ask a question, because
a command takes `--yes`, and that has no `--no-input` from `NoInput` at its
root. A tool opts out of `Rule::NoInput` with a reason, and the opt-out report
says that an agent with a terminal then cannot turn questions off
([opt-outs](../adoption/opt-outs.md)).

Why: ADR-0043, ADR-0036.
