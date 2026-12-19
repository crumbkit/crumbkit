# ADR-0273. One crate holds crumbkit's unsafe code

- Date: 2026-12-19
- Status: accepted
- Supersedes: ADR-0009, which it amends

## Context

crumbkit-process's `forward` feature and crumbkit-usage's signal thread
installed handlers for signals that the tool started with ignored, so a tool
started with nohup ended on SIGHUP, and a background job of a
non-interactive shell ended on SIGINT. Leaving such a signal alone needs its
disposition, which only `sigaction` reads without installing a handler. No
safe crate offers that read, and ADR-0009 forbade unsafe code everywhere.

## Decision

- A new published crate, crumbkit-signal, holds crumbkit's only unsafe
  code: `is_ignored`, one read-only `sigaction` call on Unix. Each of its
  two unsafe blocks holds one operation and a SAFETY comment. On Windows
  the crate compiles empty.
- The workspace keeps `unsafe_code = "forbid"`, and every other package
  inherits it. crumbkit-signal copies `[workspace.lints]` with
  `unsafe_code = "deny"`, so its one function carries `#[expect]`, and adds
  clippy's `undocumented_unsafe_blocks` and `multiple_unsafe_ops_per_block`.
- `cargo xtask check` fails when the workspace's lint is not `forbid`, when
  another package does not inherit the workspace lints, or when
  crumbkit-signal's tables differ in any other entry.

## Consequences

`forward::install` and the usage log's thread leave alone a signal that the
tool started with ignored. A tool that adopts either builds one more small
crate, with libc, which signal-hook already brings. A script that expected
a tool started with nohup to end on SIGHUP now sees it keep running.

Considered: a `-sys` crate name, which promises bindings to a native
library; unsafe code inside crumbkit-process and crumbkit-usage, which
spreads it over two crates; a crate outside crumbkit, such as nix, which
brings far more code for one call; and leaving the limit documented.
