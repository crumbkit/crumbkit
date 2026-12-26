# ADR-0299. A tool finds the file a link leads to for a write

- Date: 2026-12-26
- Status: accepted
- Supersedes: ADR-0221, which it amends

## Context

`write_atomically` replaces a symbolic link at its target with a regular
file and never follows it. A tool that edits a file a person keeps as a
link, such as a configuration file that links into a repository, wants
the link kept and the file it leads to changed. Two tools each read the
links themselves before the write: one follows at most 40 links and
ignores every error, and one canonicalizes the path, which fails when
the file does not exist yet.

## Decision

- `link_target(path)` returns the path a write should replace. It
  checks `path` with `lstat`, reads each symbolic link and goes on with
  the path it names, relative to the link's directory unless absolute,
  and returns the first path that is not a link, or the missing path of a
  link that leads nowhere, so the write creates it.
- It follows at most 40 links, the number Linux follows, and a 41st
  fails with the operating system's error for too many links, `ELOOP` on
  Unix and `ERROR_CANT_RESOLVE_FILENAME` on Windows, so a loop of links
  fails as a lookup through it would.
- On Unix it checks the owner of each link it reads, which is the last
  component of the path it was given or of a path a link names, and
  fails with `PermissionDenied` when neither the caller's effective user
  nor root owns it. Root is trusted because system links such as `/var`
  on macOS belong to root. Links in the directories above that last
  component are left to the write and not checked.
- An `lstat` that fails other than with `NotFound`, and a failed
  `readlink`, return their error, so a tool does not write to a path it
  could not check.
- The result is not canonical, so it fits a file that does not exist
  yet.
- `write_atomically` itself does not change. A write follows a link only
  when the tool asks with `link_target`.

## Consequences

A tool keeps a person's link with one call before the write. The links
are read when the call runs, so a program that replaces a link before
the write changes the file the write reaches, and the rustdoc tells a
tool to call it only when the chain passes through no directory that
other users can write. Calling it only for such a path is the only
protection against another user who puts a directory link in a directory
they can write, or moves a link there. On Windows the owner is not
checked.

Considered: a `Mode` or a flag on `write_atomically` that follows the
link, which would make every write decide and would put the read of the
links inside the write's steps; and `fs::canonicalize`, which fails for
a missing file and resolves every directory above it too.
