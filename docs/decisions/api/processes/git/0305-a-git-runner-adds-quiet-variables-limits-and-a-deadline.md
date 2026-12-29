# ADR-0305. A git runner adds quiet variables, limits and a deadline

- Date: 2026-12-26
- Status: accepted

## Context

Four tools run git through `run`, and each wrote the same steps: a stdout
limit, the end of stderr, a deadline, variables that stop git or ssh
asking at a terminal, and a match that checks the over-limit flag beside
the outcome. The variables differed between them, so one tool's sync
could hang on a passphrase question that another's refused.

## Decision

- An off-by-default `git` feature adds `Git`, with `program`, `dir`,
  `env`, `c_locale`, `stdout_limit`, `stderr_limit`, `deadline` and
  `escalation`. It adds no dependency.
- Every command gets `GIT_TERMINAL_PROMPT=0`, `GIT_ASKPASS=false`,
  `SSH_ASKPASS_REQUIRE=force` and `SSH_ASKPASS=false`, after the caller's
  variables, so a caller cannot undo them. git uses `GIT_ASKPASS` in
  place of a `core.askPass` setting. They cover git's password questions
  and the askpass questions of OpenSSH 8.4 or later. Only a deadline bounds an
  older ssh, an editor, a pinentry program or a credential helper, and
  `Git` sets none by default. `LC_ALL=C` is set only on request,
  because it changes the language of every message the person sees.
- The runner never clears or removes a variable, so git reads the
  person's configuration. `Git::command` gives the command, so a tool can
  remove a variable or add settings of its own.
- `run` returns `GitOutput` for any status, so a refusal is not an error.
  It returns `GitError::OverLimit` when `ChildFinished::ended()` says the
  output passed its limit, also when git exited first.
- Messages never repeat git's arguments or output. `Debug` on `Git`
  hides the caller's variable values, which can hold a credential, and
  `Debug` on `GitOutput` and `GitError` prints lengths in place of output.

## Consequences

A tool that runs git keeps its own refusal codes and drops its copy of
the run settings and the outcome match. A person's askpass helper, an
editor's helper and a `core.askPass` setting no longer answer git or ssh
during a run.

Considered: clearing the environment, which would lose the person's
configuration and break `GIT_SSH_COMMAND` set outside the tool; and
returning an error for a status that is not success, which would hide
git's refusal behind the runner's own message.
