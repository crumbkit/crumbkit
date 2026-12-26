# ADR-0309. A tool reads a whole file only when it fits a limit

- Date: 2026-12-26
- Status: accepted

## Context

Five places in the tools read a whole file with a size bound, so that
they never take more than a set number of bytes from it. Each opens the
file and reads one byte past its limit. Three fail when that extra byte
arrives, and two hand the bytes back and let their caller see that the
file was too large. Each names the fault in its own words.

## Decision

- `read_capped(path, most)` opens `path` as `File::open` does and reads
  at most `most` plus one bytes.
- A file that holds more than `most` bytes fails with `FileTooLarge`,
  and the message names the path and the limit. The function never hands
  back part of a file, so no caller mistakes a cut file for a whole one.
- The limit is a `u64`, the type of a file's length and of
  `Read::take`, and the largest limit reads any file without overflow.
- It returns bytes. A tool that needs text converts them, so the
  function decides nothing about encodings.
- Open and read errors come back unchanged, so a tool maps `NotFound`
  and the others to its own refusals.

## Consequences

Each of the five places can call it for the bytes. The two that handed
back a cut file get an error in its place and refuse the file from that
error. One of the five also reads the metadata of the file it opened;
`read_capped` returns only the bytes, so that place reads the metadata
in a step of its own or keeps its own read. A file that grows while it
is read is judged by the bytes the read reaches.

Considered: returning the bytes read with a flag that says whether the
file was larger, which keeps a cut file in a caller's hands; checking
the file's length with `metadata` first, which a growing file or a
special file such as `/dev/zero` defeats; and returning a `String`,
which would decide the encoding for every caller.
