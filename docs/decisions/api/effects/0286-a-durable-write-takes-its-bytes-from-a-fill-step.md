# ADR-0286. A durable write takes its bytes from a fill step

- Date: 2026-12-24
- Status: accepted
- Supersedes: ADR-0221, which it amends

## Context

`write_atomically` takes the new bytes as one slice. A tool that copies a
large file, or computes a digest while it writes, would have to hold the
whole file in memory first, or write its own temporary file, sync and
rename beside the crate's, which is the copy that ADR-0221 set out to
remove.

## Decision

- `write_atomically_with(path, mode, fill)` takes the same steps as
  `write_atomically`, with the same temporary names, permission bits and
  `WriteStep`s, and calls `fill` with the open temporary file in place of
  writing a slice. The crate syncs the file after `fill` returns, so
  `fill` only writes.
- `fill` returns `Result<T, E>`, and the function returns the same type.
  A failure of `fill` comes back as `fill` returned it, after the
  temporary file is removed and with the target unchanged. A step of the
  write that fails comes back as `E::from(WriteError)`, so `E` needs that
  conversion, which `io::Error` already has. A tool can then keep its
  reader's failure apart from the write's in its own error type.
- `T` lets `fill` return a value it computed while it wrote, such as a
  digest or a count. A failed directory sync drops it, because the
  failure is returned in its place.
- `fill` gets `&mut File`, so it can write in parts or wrap the file in a
  buffered writer, which it flushes before it returns.
- `write_atomically` becomes a call of the same internal steps with a
  `fill` that writes the slice, and its failures keep their steps.

## Consequences

A tool streams into a replaced file through crumbkit-durable alone, and
keeps its own error type. A panic in `fill` leaves the temporary file, as
a crash does, and the next write skips its name.

Considered: a `fill` that returns `io::Result`, which would make a tool
smuggle its reader's error through `io::Error::other` and downcast it; a
new error type that wraps the caller's error and a `WriteError`, which
every caller would unpack into its own; and taking an `io::Read`, which
fits a copy and not a digest or a writer that produces bytes itself.
