# Git runs

crumbkit-process's off-by-default `git` feature gives `Git`, which runs git
through `run` so that git's password questions and ssh's askpass questions
fail at once.

## The command

`Git::command(args)` builds the command that `Git::run(args)` starts:

1. The program, `git` from the `PATH` unless `Git::program` names another.
2. `-C <dir>` when `Git::dir` is set, then `args`.
3. The variables the caller added with `Git::env`, such as
   `GIT_SSH_COMMAND` or `GIT_NO_LAZY_FETCH`.
4. The variables of `QUIET`, which come after the caller's, so a caller
   cannot undo them:
   - `GIT_TERMINAL_PROMPT=0`: git fails at once in place of asking for a
     user name or a password.
   - `SSH_ASKPASS_REQUIRE=force` and `SSH_ASKPASS=false`: ssh asks the
     program `false` in place of the terminal or the person's own askpass
     helper, so a question for a passphrase or a host key fails at once.
   This needs OpenSSH 8.4 or later. An older ssh asks at the terminal,
   which stops git's group because the group is in the background, and
   the run then waits for its deadline. An editor or a pinentry program
   that git starts is not covered either.
5. `LC_ALL=C`, only when `Git::c_locale` is set, so git's messages are in
   English.

The child inherits the rest of the tool's environment. git reads the
person's configuration, and a `GIT_DIR`, `GIT_ASKPASS` or other git
variable that the tool inherited reaches git too. The runner never removes
a variable. A tool that must not pass one on builds the command with
`Git::command` and removes it there.

## The run

A run reads the null device as git's input, keeps standard output whole up
to `Git::stdout_limit` (1 MiB by default), and keeps the last
`Git::stderr_limit` bytes of standard error (64 KiB by default). git starts
in a process group of its own, and the run stops that group with the
escalation from `Git::escalation` at the deadline or the limit.

| git | `Git::run` returns |
| --- | --- |
| cannot start | `GitError::Start` |
| exits with any status, standard output within `stdout_limit` | `Ok(GitOutput)` with `status`, `stdout` and `stderr` |
| still runs at the deadline | `GitError::TimedOut` with the end of standard error |
| prints more than `stdout_limit` bytes on standard output, whether the run stopped git or git exited first | `GitError::OverLimit` with the end of standard error |
| cannot be followed to its end | `GitError::Run` |

A status that is not success is not an error, so the caller reads git's
refusal from `GitOutput::stderr`. An error's message names what happened
and never repeats git's arguments or output. `Debug` on `Git` prints the
names of the caller's variables and not their values.
