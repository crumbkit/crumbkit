# ADR-0291. A durable create links a synced file to a new name

- Date: 2026-12-25
- Status: accepted
- Supersedes: ADR-0221, which it amends

## Context

`write_atomically` replaces whatever is at the target. A tool that must
create a record only when none exists, so that two runs never overwrite
each other, cannot use it. An open with `create_new` on the target
refuses an existing file, but a reader or a crash can then find the file
empty or half written.

## Decision

- `create_atomically(path, bytes, mode)` writes and syncs a temporary
  file with the names, permission bits and steps of `write_atomically`,
  then gives it the name `path` with a hard link, removes the temporary
  name and syncs the directory.
- A hard link never replaces anything, so anything at `path`, including
  a symbolic link, fails with `AlreadyExists` and is left unchanged and
  never followed. Of two writers that create one path at once, one
  creates it.
- The link is a new `WriteStep`, `Link`, so a caller tells a taken path
  (`AlreadyExists` at `Link`) from 16 taken temporary names
  (`AlreadyExists` at `Create`). `WriteStep` is `#[non_exhaustive]`, so
  adding it breaks no caller.
- `Mode::Keep` gives `0666` less the umask, because a file at `path`
  makes the create fail.
- The directory-sync message no longer says "replaced", so it fits both
  functions.

## Consequences

A reader finds no file or the whole file. A crash between the link and
the removal leaves the temporary name too, which the next write skips.
The function fails at `Link` on a file system without hard links, such as
FAT.

Considered: `renameat2` with `RENAME_NOREPLACE` on Linux and `renamex_np`
with `RENAME_EXCL` on macOS, which leave no second name but need a call
for each system and fail on some file systems that support links; and an
open with `create_new` on the target, which a reader can see half
written.
