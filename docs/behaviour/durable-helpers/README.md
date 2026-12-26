# Durable file helpers

This page covers the helpers of the crumbkit-durable crate that go with
a write. [Durable files](../durable-files.md) covers replacing, creating
and locking a file. The rustdoc of
[`link_target`](../../../crates/crumbkit-durable/src/link.rs) describes
the item.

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

It follows at most 40 links, the number Linux follows in one lookup. A
41st link fails with the operating system's error for too many links,
`ELOOP` on Unix and `ERROR_CANT_RESOLVE_FILENAME` on Windows. An `lstat`
that fails other than with `NotFound`, such as with `NotADirectory` for
a path below a regular file, returns its error, and so does a failed
`readlink`.

Only the last component of each path is checked, so links in the
directories above it stay in the result, which is neither absolute nor
canonical. The links are read when the function runs, and a program that
replaces one before the write changes which file the write reaches, so
a tool should call it only for a path whose directories other users
cannot write.

On Windows the tests cover only paths that are not links, because creating
a link there needs a privilege.

Why: ADR-0299.
