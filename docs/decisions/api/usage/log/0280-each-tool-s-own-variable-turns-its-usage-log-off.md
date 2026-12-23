# ADR-0280. Each tool's own variable turns its usage log off

- Date: 2026-12-23
- Status: accepted
- Supersedes: ADR-0272, and ADR-0079, which it amends
- Missed: ADR-0272 named the switch after the library, so a tool's users had to learn that its author builds with crumbkit before they could turn the tool's log off, which is what ADR-0079 set out to avoid.

## Context

ADR-0272 gave every tool one switch, `CRUMBKIT_USAGE_LOG`, as an exception
to ADR-0079's rule that each variable a tool reads carries the tool's
name. The owner decided that a tool's users should not see that its author
uses crumbkit, and asked that the help of `self usage` say where the log
is and how to turn it off, which before then only a README said. A
variable named after the tool cannot be read before the tool's name is
known, and `start` runs before `parse` gives that name.

## Decision

- Each tool reads its own `<TOOL>_USAGE_LOG` variable, spelled as
  ADR-0079 spells `<TOOL>_PROGRAM`, such as `SHELF_USAGE_LOG` for shelf
  and `MY_TOOL_USAGE_LOG` for `my-tool`. crumbkit-usage no longer reads
  `CRUMBKIT_USAGE_LOG`, and keeps no alias for it. No variable turns off
  every tool at once.
- The values that leave the log on and turn it off are those of ADR-0272:
  unset, empty, or exactly `1`, `on`, `true` or `yes` in any ASCII case
  leave it on, and any other value turns it off. No value fails the tool,
  prints a message, or changes its output or exit code.
- `start` and `start_under` no longer read the switch. They install the
  observer and the recorder, and `start` starts the signal thread, as
  they do for a run whose log is on. The first report from `parse`, which
  carries the tool's name, reads the variable once. When it turns the log
  off, the run drops its recorder before it reads `<TOOL>_PROGRAM`, so the
  run writes no line, creates no directory, prints no warning about the
  program variable, and gives its children no trace ids or variables.
- The observer and the signal thread start before the switch is read and
  do not see it. They stay installed for the rest of the run with nothing
  to record, and a signal ends the run as it would with the log on, but
  writes no line. `start_under` still calls `register`, and the function
  it registers writes nothing. A test pins this.
- crumbkit-usage writes the help of `self usage` once, in the
  `self_usage_leaf!` macro, whose two notes name the log's file and the
  tool's variable. The macro checks, when the tool compiles, that the
  variable is the one the log reads for the tool's name.

## Consequences

A user turns off one tool's log with that tool's variable, and learns the
variable from the tool's own help. Turning off every tool's log takes one
variable per tool. A tool that passes a cleared environment to another
tool must pass that tool's variable on, or the nested run still logs. A
user who set `CRUMBKIT_USAGE_LOG=off` gets their logs back until they set
each tool's variable, which the CHANGELOG says. A run that never reaches
`parse` read no switch, but it also never wrote a line, because a line
needs the tool's name.

Considered: keeping `CRUMBKIT_USAGE_LOG` beside the new variables, which
leaves the library's name in each tool's documentation; reading the
switch in `start` from a name the tool passes to it, which changes the
signature of `start` in every tool and repeats the name that `parse`
already gives; and starting the observer and signal thread only after the
switch is read, which would let a signal that arrives during parsing go
unhandled by the log.
