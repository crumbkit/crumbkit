# Durable file helpers

This page covers the helpers of the crumbkit-durable crate that go with
a write or a lock, and its read of a file within a limit. [Durable
files](../durable-files.md) covers replacing, creating and locking a
file. The rustdoc of
[`link_target`](../../../crates/crumbkit-durable/src/link.rs),
[`private_dir`](../../../crates/crumbkit-durable/src/private_dir.rs) and
[`read_capped`](../../../crates/crumbkit-durable/src/read.rs) describes
each item.

## Following a path's links

A write replaces a symbolic link at its target with a regular file. A
tool that keeps the link, such as a configuration file that links into a
repository, writes to `link_target(path)` in place of `path`.

`link_target` checks `path` with `lstat`. When it is a symbolic link, it
reads the link and goes on with the path the link names, which is
relative to the link's directory unless it is absolute. It returns the
first path that is not a link: a regular file, a directory, anything else,
or nothing. A link that leads nowhere gives the missing path, so the
write creates the file there and keeps the link. A path that is not a
link comes back unchanged.

On Unix it checks the owner of each link it reads, which is the last
component of the path it was given or of a path a link names. A link
that neither the process's effective user nor root owns fails with
`PermissionDenied` and a message that names the link and the owner's
uid. Links in the directories above that last component are not checked,
and the write follows them.

It follows at most 40 links, the number Linux follows in one lookup. A
41st link fails with the operating system's error for too many links,
`ELOOP` on Unix and `ERROR_CANT_RESOLVE_FILENAME` on Windows. An `lstat`
that fails other than with `NotFound`, such as with `NotADirectory` for
a path below a regular file, returns its error, and so does a failed
`readlink`.

The result is neither absolute nor canonical. The links are read when
the function runs, and a program that replaces one before the write
changes which file the write reaches. A user who can write to a
directory that the path or one of its links passes through can choose
the file, by putting a directory link in it or by moving a link into or
out of it. A tool should therefore call it only for a path whose chain
of links passes through no directory that other users can write.

On Windows the owner is not checked, and a directory junction counts as
a link, so a junction gives its directory and the write that follows
fails. Windows itself follows up to 63 links, so a chain of 41 to 63
links that Windows resolves fails here. The tests there cover only paths
that are not links, because creating a symbolic link needs a privilege.

Why: ADR-0299.

## Making a private directory

A tool that keeps a socket or a file that holds a secret puts it in a
directory that only the tool's user can use, and calls
`private_dir(path)` before it uses the directory.

`private_dir` makes `path` when nothing is there, with mode 0700 less
the umask on Unix. It makes no parent, so a missing parent fails with
`NotFound`. Then, for a directory it made and one that was already there
alike, it reads `path` with one `lstat`, which does not follow a link at
`path`:

- Something that is not a directory, a symbolic link included, fails
  with `NotADirectory`.
- On Unix, a directory that the process's effective user does not own
  fails with `PermissionDenied` and a message that names the owner's
  uid.
- On Unix, a directory whose mode gives its group or other users any
  access fails with `PermissionDenied` and a message that names the
  mode.

A directory that fails is left as it is. Its mode is not narrowed and
nothing in it is removed, because a directory that others could use may
already hold their files.

The directories above `path` are not checked, and `path` is read once,
when the function runs. Another user who can write to a directory above
`path` can move the checked directory away or put a link in its place
before the tool uses it, so a tool should call it only for a path whose
directories above it no other user can write.

On Windows it checks only that `path` is a directory and not a link or a
junction. The owner and the access list are not checked, and a new
directory takes its access list from its parent.

Why: ADR-0307.

## Reading a file within a limit

A tool that reads a whole file, such as a configuration file or a saved
report, calls `read_capped(path, most)` so that it reads no more than
one byte past a limit it chooses.

`read_capped` opens `path`, following a symbolic link as `File::open`
does, and reads at most one byte more than `most`. It returns the bytes
when the file holds at most `most` bytes. A file that holds more fails
with `FileTooLarge` and a message that names the path and the limit. The
read stops one byte past the limit, so an endless file, such as
`/dev/zero`, fails the same way. A file that grows while it is
read is judged by the bytes the read reaches.

An open or a read that fails returns the operating system's error, such
as `NotFound` for a missing file and, on Unix, `IsADirectory` for a
directory. The bytes are not checked as text; a tool that needs text
converts them itself.

Why: ADR-0309.
