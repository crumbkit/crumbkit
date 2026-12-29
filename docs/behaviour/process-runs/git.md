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
   - `GIT_ASKPASS=false`: git asks the program `false` for a user name or
     a password, in place of a `core.askPass` setting or an editor's
     askpass helper.
   - `GIT_TERMINAL_PROMPT=0`: git fails at once in place of asking at the
     terminal.
   - `SSH_ASKPASS_REQUIRE=force` and `SSH_ASKPASS=false`: ssh asks the
     program `false` in place of the terminal or the person's own askpass
     helper, so a question for a passphrase or a host key fails at once.
5. `LC_ALL=C`, only when `Git::c_locale` is set, so git's messages are in
   English.

`SSH_ASKPASS_REQUIRE` needs OpenSSH 8.4 or later. An older ssh asks at the
terminal, which stops ssh because git's group is in the background. An
editor, a pinentry program, a hardware key's touch and a credential helper
that the person set up are not covered by `QUIET` either. Only
`Git::deadline` bounds these, so a run without a deadline can wait on them
forever.

The child inherits the rest of the tool's environment. git reads the
person's configuration, and a `GIT_DIR`, `GIT_SSH_COMMAND` or other
variable outside `QUIET` that the tool inherited reaches git too. The
runner never removes a variable. A tool that must not pass one on builds
the command with `Git::command` and removes it there.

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
names of the caller's variables and not their values, and `Debug` on
`GitOutput` and `GitError` prints the length of git's output and not its
bytes.
