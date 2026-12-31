# ADR-0307. A tool makes a directory that only its owner can use

- Date: 2026-12-26
- Status: accepted

## Context

Four places in the tools check a directory for a socket or for state
that only the tool's user should reach, and read it with `lstat`. Three
of them also create it with mode 0700 when it is missing, and one of
those makes the missing parents too. They differ in what they accept:
two want the mode to be exactly 0700, one refuses any group or other
bit, and one narrows a wider mode to 0700 in place. Each names the fault
in its own words.

## Decision

- `private_dir(path)` makes `path`, and no parent, with mode 0700 less
  the umask, and accepts a directory that is already there.
- It then reads `path` with one `lstat`. Anything that is not a
  directory, a symbolic link included, fails with `NotADirectory`. On
  Unix a directory that the effective user does not own, or whose mode
  has any group or other bit, fails with `PermissionDenied`, and the
  message names the owner's uid or the mode.
- A directory that fails is left as it is. It is not narrowed, because a
  directory that others could use may already hold their files, and a
  narrower mode would not remove them.
- The rule is "no group or other bit" rather than exactly 0700, so a
  umask that clears an owner bit, or a directory whose owner set 0300,
  still passes. Those bits give no one else access.
- It returns `io::Error`, as `link_target` does, so a tool maps the kind
  to its own refusal and shows the message.
- On Windows it checks only that `path` is a directory and not a link or
  a junction, because an access list takes more than a mode to read, and
  the three places it replaces are Unix code.

## Consequences

One call replaces three of the four copies. The fourth runs as root on
behalf of another user. It checks the directory against that user's uid
and never creates it. `private_dir` compares the owner only with the
effective user, so the fourth keeps its own check. When the tool that
narrowed a wide mode moves to `private_dir`, it will get an error
instead and must tell the person what to do. The directories above
`path` are not checked and `path` is read once, so the rustdoc tells a
tool to call it only for a path whose directories above it no other user
can write.

Considered: narrowing the mode in place, which hides that others could
already have used the directory; making missing parents with 0700,
which would choose the mode of directories the tool does not own; and a
typed fault enum, which no adopter needs beyond the message.
