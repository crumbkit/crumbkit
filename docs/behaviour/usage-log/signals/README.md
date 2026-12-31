# Signals and cut-short runs

This page is part of [Usage log](../README.md).

## Signals on Unix

The signal thread waits for SIGINT and SIGTERM. On a signal, the thread
writes the line with `"interrupted": true` and then lets the signal take its
default effect, so the process ends as it would have without the log.

- When the main thread is already writing the line, the signal thread waits
  a bounded time for that write to finish before the signal takes effect.
- When the signal thread is already writing the line as `main` ends, the
  guard waits for that write in the same way before `main` returns.
- The bound covers the lock wait and a trim on a slow disk.
  [`recorder.rs`](../../../../crates/crumbkit-usage/src/recorder.rs) states it
  as 500 ms, which is also the longest a person who presses Ctrl-C waits for
  the tool to end.
- The thread leaves alone SIGINT or SIGTERM when the process started with
  it ignored, such as SIGINT in a background job of a non-interactive
  shell, so the signal stays ignored and the line is written when the run
  ends.
- SIGHUP is left alone, so a run under `nohup` behaves as it would without
  the log.

Why: ADR-0029, ADR-0273.

## Signals on Windows

On Windows the signal thread waits for SIGINT alone, which the C runtime
raises on Ctrl-C. A signal-hook flag records the signal, and the thread
checks it every 50 ms. After the line, the thread ends the process with
`STATUS_CONTROL_C_EXIT`, the exit code that Ctrl-C gives a process without a
handler. Ctrl-Break, closing the console, logging off and shutting down end
the process with no line, because the C runtime raises no SIGINT for them
and a console control handler for them needs unsafe code.

Why: ADR-0029.

## A tool that handles its own signals

The log's thread always handles SIGINT and SIGTERM: it writes the line with
`"interrupted": true` and lets the signal end the process. A handler that
the tool installs through signal-hook runs beside the thread, which still
ends the process. A handler that replaces the signal's action directly, as
the ctrlc crate does, removes crumbkit's listener, and the line then
records the exit without `interrupted`.

A tool whose own code ends it on a signal calls `start_under` in place of
`start`. `start_under` starts no signal thread and takes no signal, and it
passes a function that writes the line with `"interrupted": true` to the
tool's code. The function waits at most 500 ms for the recorder's lock,
does nothing once the line is written, and must not run inside a signal
handler. A tool with crumbkit-process's `forward` feature passes
`forward::clean_up` before it registers any other clean-up, so the forwarder
ends the tool, writes the line first and takes SIGHUP as well. An extension's `write` then runs
while the forwarder holds its list's lock, so it must not start a run in
`Scope::Group` or `Scope::Session`. The rustdoc of
[`start_under`](../../../../crates/crumbkit-usage/src/recorder.rs) says so.

Why: ADR-0029, ADR-0095, ADR-0179.

## Child processes

crumbkit tells the observers when a command hands the terminal to a child
and, on Windows, when the child exits. Once a command has handed the
terminal to a
[child process](../../output/child-processes.md), the signal thread skips
SIGINT for the rest of the run on Unix, and while the child runs on
Windows, so Ctrl-C ends only the child. A child that a signal ended marks
the line `"interrupted": true`, and the command reports its exit through
`ended`.

Why: ADR-0029, ADR-0042, ADR-0057.

## Cut-short and empty results

- A listing that the [output budget](../../output/budget/README.md) cut short, and a
  stream that stopped at the budget, mark the line `"truncated": true` with
  `code` set to the over-budget code. A cut listing still exits with 0.
- A [listing](../../output/listings/README.md) that left rows out because of
  `--limit`, or because of a source that the tool did not count, also marks
  the line `"truncated": true`, without a code.
- A listing or stream that had no rows and printed the empty note marks the
  line `"empty": true`.

Why: ADR-0029, ADR-0046, ADR-0050.
