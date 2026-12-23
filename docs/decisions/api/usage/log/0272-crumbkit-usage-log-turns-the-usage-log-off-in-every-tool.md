# ADR-0272. CRUMBKIT_USAGE_LOG turns the usage log off in every tool

- Date: 2026-12-19
- Status: superseded by ADR-0280
- Supersedes: ADR-0029 and ADR-0079, which it amends

## Context

Every tool that calls `start` wrote `usage.jsonl` under the user's state
directory, and nothing let the user turn the log off. A user who does not
want the log needs one setting that holds for every tool built with
crumbkit-usage, including tools that one tool starts. ADR-0079 gives each
variable that crumbkit reads the tool's name, such as `SHELF_PROGRAM`, and a
variable named after one tool cannot turn every tool's log off at once.

## Decision

- `CRUMBKIT_USAGE_LOG` turns the usage log off in every tool built with
  crumbkit-usage. It is the exception to ADR-0079's naming, because it
  concerns the user's machine and every tool on it.
- An unset or empty variable leaves the log on, and so does exactly `1`,
  `on`, `true` or `yes`, in any ASCII case, with no spaces around it. Any
  other value turns the log off, such as `0`, `off`, `false`, `no`, a typo
  such as `disabled`, a value with spaces around it, and a value that is not
  UTF-8. A wrong off costs only local data, so a value that is not
  understood turns the log off.
- No value fails the tool, prints a message, or changes the tool's output
  or exit code.
- `start` and `start_under` read the variable first. With the log off, the
  run installs no observer or recorder, starts no signal thread, never
  calls `register`, and reads neither the trace context nor the tool's
  `<TOOL>_PROGRAM` variable, so it writes no file, creates no directory and
  prints no warning about the program variable.
- A tool turns its own log off in code by not calling `start`, so the
  crate adds no API for it.
- A log written earlier stays until the user deletes it.

## Consequences

One setting turns the log off for every crumbkit tool. A tool that clears
the environment of the crumbkit tools it starts must pass
`CRUMBKIT_USAGE_LOG` on, or a nested run still logs. A user who writes a
value such as `enabled` meaning on gets no log and no message.

Considered: one variable per tool, such as `SHELF_USAGE_LOG`, which cannot
turn every tool off at once; honouring `DO_NOT_TRACK`, which concerns
sending data, and the log sends nothing; treating an unknown value as on,
which keeps logging for a user who tried to turn the log off; and a code
API to turn the log off, which `start` already gives by not being called.
