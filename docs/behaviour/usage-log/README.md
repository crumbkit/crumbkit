# Usage log

The usage log appends one JSON line per run of a tool to a file on the
user's machine, from the crumbkit-usage crate. This page covers starting
the log, each run's reports, the line, the file, and concurrent runs and
signals. The
[trace context](trace-context.md) page covers the trace ids, the
[usage report](report.md) page the reports, the
[program](program/README.md) page how a program marks its runs, and the
[off](off/README.md) page how a user turns the log off.

## The crate and its platforms

The log is the crumbkit-usage crate, which depends on crumbkit. A tool that
does not depend on it compiles none of the log's code. crumbkit-usage's
[`Cargo.toml`](../../../crates/crumbkit-usage/Cargo.toml) lists the crates
that it adds and why. The crate builds on Unix and
Windows, and a build for any other target fails. The calls that differ
live in [`platform.rs`](../../../crates/crumbkit-usage/src/platform.rs),
and the rest of the log has no `cfg`.

Why: ADR-0029, ADR-0003.

## Starting the log

A tool depends on crumbkit-usage and adds one line to `main`:
`let _log = crumbkit_usage::start();`. The rustdoc of
[`start`](../../../crates/crumbkit-usage/src/recorder.rs) states what
`start` does, what the guard does when it drops, and when a run installs no
recorder, such as a second `start` in one process or a run that answers a
shell's [completion request](../parsing/completion.md). `start` installs the
log as one of the process's [run observers](../run-observer/README.md) with
`crumbkit::events::observe`, beside any observer the tool installed first.

`start` never builds the command tree. `parse` gives the recorder the
tool's name and version, so a run that ends before `parse` writes no line.

Why: ADR-0029, ADR-0057.

## Run records

[Run records](record/README.md) has its own page: what each part of a run reports, the record, the tool's own facts and what the record never holds.

## Caller and session

`caller` is the id that is-ai-agent gives for the coding agent that ran the
tool, such as `claude-code`, read through `crumbkit::agent::detect`, which also
decides whether a person can answer a question
([terminal detection](../output/terminal.md)). Without an agent, `caller`
is `person` when standard input is a terminal and `unknown` otherwise.

`session` is the keyed hash of the agent's session id, or of the parent
process id when the agent gives none, so the runs of one session or one
shell share a value. On Windows the fallback is the Windows Terminal tab's
`WT_SESSION`, or the text `windows` outside Windows Terminal, because
reading the parent process id there needs unsafe code. Outside
Windows Terminal, every run without an agent shares one session.

Why: ADR-0029, ADR-0043.

## Hashes and their key

`session` and `args` are keyed SipHash-2-4 hashes, written as 16 lowercase
hex digits. `args` hashes every word after the tool's name, each with its
length, so identical command lines share a hash and different ones almost
never do.

The key is 16 random bytes from `/dev/urandom`, or from getrandom on
Windows, kept in `usage.key` beside the log with mode 0600 on Unix.

- A run that finds `usage.key` missing or of the wrong length, such as one
  left by an older version, takes the lock on `usage.lock` and reads the
  key again. It keeps a 16-byte key that another run wrote meanwhile, and
  otherwise writes a new key through [durable files](../durable-files.md),
  so two runs that find it damaged at once end with the same key.
- A crash leaves the old key or the new one, never part of one.
- A run that cannot take the lock within 100 ms or write the key writes no
  line. It drops the lock before its append.

Why: ADR-0029, ADR-0223.

## The log file

The log is `<state dir>/<tool>/usage.jsonl`. On Unix the state directory is
`$XDG_STATE_HOME`, or `~/.local/state` when that variable is unset, empty or
relative, as etcetera gives it. On Windows the state directory is
`XDG_STATE_HOME` when it is absolute and otherwise `%LOCALAPPDATA%`, which is
local to the machine and never roams.

crumbkit creates the directory with mode 0700, and the log and its lock file
`usage.lock` with mode 0600. On Windows the directory and files inherit the
access control list of `%LOCALAPPDATA%`, which admits the user, the
administrators and the system. crumbkit leaves that list unchanged, because
setting a narrower one needs unsafe code.

Why: ADR-0029.

## Appending, locking and trimming

- A run appends its line while it holds the lock on `usage.lock`, which it
  takes through [durable files](../durable-files.md). It waits for at most
  100 ms, and when the lock is still held it drops its line. The lock has a
  file of its own, which is never renamed.
- A line longer than 1 KiB is dropped.
- When the log is over its size limit, the run keeps its newest whole lines
  that fit in half of the limit and then appends its own, while it holds the
  lock, so at least half the limit of new lines goes in before the next
  trim. [`file.rs`](../../../crates/crumbkit-usage/src/file.rs) states the
  sizes: a 10 MB limit and 5 MB kept.
- The trim closes its handle on the old log and writes the kept lines
  through [durable files](../durable-files.md), which sync a temporary file
  in the same directory and rename it over `usage.jsonl`, so a run that
  ends during a trim leaves either the old log or the new one.
- A last line without a newline is a write that ended early. A trim drops
  it, and the next append starts on a new line, so the torn line never joins
  the next record.
- Each run writes at most one line. Recording never changes the tool's
  output or exit code: every failure to write is silent, and a poisoned lock
  counts as no recorder.

Why: ADR-0029.

## Signals and cut-short runs

[Signals and cut-short runs](signals/README.md) has its own page: signals on Unix and Windows, a tool that handles its own signals, child processes and cut-short and empty results.
