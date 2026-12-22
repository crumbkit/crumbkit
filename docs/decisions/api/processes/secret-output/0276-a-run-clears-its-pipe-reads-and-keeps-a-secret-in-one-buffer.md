# ADR-0276. A run clears its pipe reads and keeps a secret capture in one buffer

- Date: 2026-12-22
- Status: accepted
- Supersedes: ADR-0171, which it amends

## Context

A tool that runs a password manager or a token command reads a secret from
the child's standard output. crumbkit-process read each pipe through a
stack buffer of 8 KiB that it never cleared, and kept a whole capture in a
plain `Vec<u8>` that reallocated as it grew, so copies of the secret stayed
in the tool's memory after the run returned. Three tools copied the stream
into a cleared buffer of their own through a copy function to avoid this.

## Decision

- Every reader holds its chunk buffer in a `Zeroizing` array and clears the
  bytes of each read once the capture and the copy function have seen
  them. The `Zeroizing` wrapper clears the whole buffer when the reader
  ends, returns an error or unwinds. Every capture gets this, with no
  setting.
- `Capture::secret(limit)` returns a `WholeCapture` marked secret. Its
  keeper reserves a `Zeroizing<Vec<u8>>` of capacity `limit` before the
  first read and keeps at most `limit` bytes, so the buffer never
  reallocates. `WholeCapture::over` applies to it as to a whole capture.
- `Captured` keeps its bytes in a `Zeroizing<Vec<u8>>`, so every capture
  clears its bytes when it drops. `Captured::into_bytes` still returns a
  `Vec<u8>`, which is not cleared.
- `ChildFinished::into_secret_stdout` and `into_secret_stderr` move the
  buffer out as a `Zeroizing<Vec<u8>>` without copying it.
- The `Debug` output of a secret `Captured`, and so of a `ChildFinished`
  that holds one, prints the byte count only.

## Consequences

A tool reads a secret from a child with `Capture::secret` and
`into_secret_stdout`, and needs no copy function and buffer of its own. A
secret capture reserves `limit` bytes up front, so its limit should be the
most bytes the secret can take.

The crate clears only the bytes it holds. The operating system's pipe
buffer, the child's memory, copies that the compiler leaves in registers or
on the stack, swap, core dumps, copies that the caller makes, and the grown
buffers of whole, tail and lines captures stay out of reach.

Considered: clearing tails and line queues, which move their bytes as they
grow and would need a fixed buffer of their own; locking the buffer's pages
in memory, which needs unsafe code or a new dependency; an opt-in for
clearing the chunk buffer, which costs one write of each read's bytes and
so is on for every capture.
