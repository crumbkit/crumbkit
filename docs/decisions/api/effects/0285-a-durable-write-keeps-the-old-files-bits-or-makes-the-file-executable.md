# ADR-0285. A durable write keeps the old file's bits or makes the file executable

- Date: 2026-12-24
- Status: accepted
- Supersedes: ADR-0221, which it amends
- Missed: ADR-0221 gave `write_atomically` only two modes, so a tool that replaces a file a person made `0640` or `0755`, or installs a program, set the bits itself after the write or kept its own copy of the write.

## Context

Tools built on crumbkit replace files that a person owns, such as a
configuration file or a checked-out script, and install programs. Each
keeps its own temporary-file write for these, because `Mode::Private` and
`Mode::Umask` either narrow such a file or lose its executable bits. A
`chmod` after `write_atomically` would leave the file with the wrong bits
for a moment and after a crash.

## Decision

- `Mode::Keep` gives the new file the permission bits of the regular file
  at the path when the write begins, read with `lstat`. When the writing
  process's effective user owns that file, the bits are set exactly on the
  temporary file with `fchmod` before any byte is written, so the umask
  does not reduce them. The temporary file is created with only the kept
  owner bits until then, so it never holds wider bits than the final ones.
- A regular file that another user owns gives its bits less the umask.
  Another user who can create files in the folder, such as a shared or
  sticky folder, could otherwise plant a `0666` file and so choose bits
  wider than the writer's umask allows.
- `Mode::Keep` drops the set-user-ID, set-group-ID and sticky bits, because
  a rewritten file is new content that its old privileges were never
  granted to, as Linux and macOS clear set-user-ID when an unprivileged
  process writes to a file. The new file is owned by the writing process's
  user. Its group is the one that any new file in the folder gets.
- When nothing is at the path, or a symbolic link or anything else that is
  not a regular file is there, `Mode::Keep` gives `0666` less the umask, as
  `Mode::Umask` does. A link's target never lends its bits, as the write
  never follows the link.
- An `lstat` that fails other than with `NotFound` fails the write at
  `WriteStep::Create` before any file is opened, so a file whose bits
  cannot be read is never widened to the umask's. A failed `fchmod` fails
  at `WriteStep::Create` and removes the temporary file.
- `Mode::Executable` gives `0777` less the umask, and never keeps the old
  file's bits.
- `Mode` becomes `#[non_exhaustive]`, so later modes do not break a
  caller's `match`. On Windows every mode stays ignored.

## Consequences

A tool replaces a file a person owns or installs a program through
crumbkit-durable alone. A caller that matched `Mode` exhaustively adds a
wildcard arm once. The bits come from the file at the start of the write,
so a `chmod` by another process during the write is lost, as the old file
itself is.

Considered: keeping the special bits, which would hand a set-user-ID file's
privileges to content that never had them; following a symbolic link to
read its target's bits, or taking another user's file's bits exactly,
either of which would let a planted entry choose the new file's bits; a separate function that takes raw bits, which every caller
would fill from its own `stat`.
