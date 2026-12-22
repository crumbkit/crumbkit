# ADR-0279. Skill check reads installed tools and a skills folder that names several

- Date: 2026-12-22
- Status: accepted
- Supersedes: ADR-0200, which it amends

## Context

Installed skills sit outside any workspace, often behind symbolic links,
and name several tools. Some tools dispatch plugin commands, as
`shelf call books.add`, and list only the plugins that are on where they
run.

## Decision

- `--installed <NAME>` repeats and reads each tool from `PATH`, building
  nothing. The check runs only each tool's `commands list --all --json
  --full`, with a cleared environment, temporary XDG folders and the
  current folder. Two tools whose roots share a name are refused.
- The walk follows links to folders, reads each folder once, and skips
  names that start with `.`, for `--bin` too.
- Below a dispatcher, a missing `group.name` whose group is not listed
  gets a reason saying the group is off or removed. `--short-form` reads
  `shelf books add` as `shelf call books.add`. `--skip-group` passes and
  counts a group's lines in the new optional summary field `skipped`.
- The document stays `crumbkit/tool-skill-check/v1` (ADR-0007).

## Consequences

`docs/behaviour/help/skill-check/README.md` gives the rules. A capability
named alone gets no row, and a former name that a tool still accepts is
reported.

Considered: a rule for bare `group.name` spans, which mistakes
`review.jsonl` for a command; running tools with the person's
environment; keeping dot entries, which fails on stale copies.
