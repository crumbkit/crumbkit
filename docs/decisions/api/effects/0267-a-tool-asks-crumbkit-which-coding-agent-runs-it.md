# ADR-0267. A tool asks crumbkit which coding agent runs it

- Date: 2026-12-14
- Status: accepted

## Context

crumbkit detects a coding agent to decide whether a person can answer a
picker or a confirmation (ADR-0043). The detection was private to crumbkit,
and crumbkit-usage repeated the same environment and file reads to label the
usage log's `caller`. A tool built on crumbkit that wanted the same answer had
to depend on is-ai-agent itself or read the environment, and RUST-4 lets only
the module that owns a read make it.

One adopting tool asked for a public way to ask the question. Other tools
share the need, such as a tool that writes shorter output for an agent or
labels its own records, and crumbkit-usage is the first adopter in the tree.

## Decision

- The public module `crumbkit::agent` holds `detect() -> Option<Agent>`,
  which returns the coding agent that runs the process, or `None`. It makes
  the reads that crumbkit made before: the variables that is-ai-agent reads,
  such as `AGENT` and `AI_AGENT` and those each agent sets, and the files that
  mark an agent.
- `Agent` is crumbkit's own type with private fields. `Agent::id` returns
  is-ai-agent's id, such as `claude-code`, and `Agent::session` returns the
  agent's session id when the agent sets one. It derives `Debug`, `Clone`,
  `PartialEq` and `Eq`.
- `Agent::new` builds an agent, so that a unit test can pass a known agent
  to code that branches on one. crumbkit-usage's caller tests call it, which
  meets the rule that a public item has a caller (ADR-0085).
- `Sink` and crumbkit-usage call `detect`, so one function in the workspace
  reads the agent environment. A test that runs a binary sets the child's
  environment, such as `AGENT=claude-code`.

## Consequences

A tool adds no dependency to learn which agent runs it, and the answer
matches the one that decides whether crumbkit asks a question. An
is-ai-agent release that renames an id changes what `Agent::id` returns,
and the usage-log tests that pin `claude-code` catch it on the bump.

Considered: re-exporting `is_ai_agent::Agent`, which would make each minor
release of is-ai-agent, now at 0.7, a breaking change to crumbkit's public
API (ADR-0002); a context accessor on `Run`, which a tool cannot reach
before `parse` or outside a handler; a test override held in a global,
which a child-process environment and `Agent::new` make unnecessary.
