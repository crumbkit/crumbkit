# ADR-0285. A durable write keeps the old file's bits or makes the file executable

- Date: 2026-12-24
- Status: accepted
- Supersedes: ADR-0221, which it amends
- Missed: ADR-0221 gave `write_atomically` only two modes, and a tool that replaces a file a person made `0640` or `0755`, or installs a program, needs a mode that keeps or sets those bits.

## Context

A tool may replace a file that a person owns, such as a configuration
file or a checked-out script, or install a program. `Mode::Private` and
`Mode::Umask` either narrow such a file or lose its executable bits. A
`chmod` after `write_atomically` would leave the file with the wrong bits
for a moment and after a crash.

## Decision

- `Mode::Keep` gives the new file the permission bits of the regular file
  at the path when the write begins, read with one `lstat`. The bits are
  set exactly, so the umask does not reduce them, only when that `lstat`
  reports the writing process's effective user as the owner and a link
  count of 1. The owner, the link count and the bits come from the same
  `lstat`, so they describe one file. Exact bits are set on the temporary
  file with `fchmod` before any byte is written, and the temporary file
  is created with only the kept owner bits until then, so it never holds
  wider bits than the final ones.
- In every other case a regular file gives its bits less the umask: when
  another user owns it, and when it has more than one link. Another user
  who can create entries in the folder could otherwise plant a `0666` file
  of their own, or a hard link to one of the writer's wider files, and so
  choose bits wider than the writer's umask allows. The cost is that the
  writer's own file with a second hard link loses any bit the umask
  removes.
- The rule promises only that condition. A link that another user planted
  to one of the writer's files whose other names the writer has since
  removed has a link count of 1 and an owner that is the writer, so its
  bits are kept exactly.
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
read its target's bits, which would let a planted link choose the new
file's bits; checking the owner without the link count, which a planted
hard link to the writer's own file passes; a separate function that
takes raw bits, which every caller would fill from its own `stat`.
