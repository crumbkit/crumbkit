# Durable files

This page covers the crumbkit-durable crate, which replaces or creates a
file so that no reader, crash or power loss finds part of the old bytes
and part of the new, and locks a lock file. The rustdoc of
[`write_atomically`](../../crates/crumbkit-durable/src/write.rs) and
[`PathLock`](../../crates/crumbkit-durable/src/lock.rs) describes the
items.

## The crumbkit-durable crate

The crate depends on no other crumbkit crate, and on Unix on rustix, for
the `O_NOFOLLOW` and `O_NONBLOCK` flags that std does not name. It prints
nothing.

Why: ADR-0221, ADR-0222.

## Replacing a file

`write_atomically(path, bytes, mode)` replaces `path` in five steps:

1. It creates a new temporary file beside `path`, named
   `.<name>.<pid>.<n>.tmp`, where `<name>` is the target's file name,
   `<pid>` the process's id and `<n>` the first number from 0 to 15 at
   which nothing exists.
2. It writes `bytes` to the temporary file.
3. It syncs the temporary file to disk, which is `F_FULLFSYNC` on macOS.
4. It renames the temporary file over `path`.
5. On Unix it syncs `path`'s directory, so the rename itself survives a
   power loss. A bare file name means the current directory.

`write_atomically_with(path, mode, fill)` takes the same steps, with
`fill` writing step 2's bytes into the open temporary file in parts, and
returns `fill`'s value. A failure of `fill` returns its own error, and a
failed step returns the `WriteError` through `From`.

The open in step 1 uses `create_new`, which never follows a symbolic link
or opens an existing file. A taken name is skipped, and its file never
opened or removed; 16 taken names fail at `Create` with `AlreadyExists`.

A symbolic link at `path` is replaced by a regular file, and the file it
leads to is left unchanged. On Unix the new file gets the bits of `mode`:
`Mode::Private` is `0600`, `Mode::Umask` `0666` less the umask, and
`Mode::Executable` `0777` less the umask. `Mode::Keep` sets the bits of the
regular file that `lstat` finds, less set-user-ID, set-group-ID and
sticky, exactly when the process's user owns it with one link,
otherwise less the umask, and `0666` less the umask with none. The function
creates no directory.

Why: ADR-0221, ADR-0285, ADR-0286.

## Creating a file

`create_atomically(path, bytes, mode)` takes steps 1 to 3, hard links the
temporary file to `path`, removes the temporary name and syncs the
directory as in step 5. A link never replaces
anything, so anything at `path`, a symbolic link too, fails at `Link`
with `AlreadyExists` and is left unchanged, and of two writers that create
one path at once, one succeeds. `Mode::Keep` gives `0666` less the umask.
On Windows the file system needs hard links, as NTFS has.

Why: ADR-0291.

## Failures

A failure returns a `WriteError` with the step that failed, the target's
path and the operating system's error. Its `Display` names the step and the
target, and converting it to an `io::Error` keeps the error's kind.

| Step | What fails | State left |
| --- | --- | --- |
| `Create` | the path has no file name (`InvalidInput`), the directory is missing or read-only, the file name is over about 236 bytes, so the temporary name passes the 255-byte limit (`ENAMETOOLONG`), 16 names are taken (`AlreadyExists`), or `Mode::Keep` cannot read or set the bits | nothing written, temporary file removed |
| `Write` | no space, an I/O error | target unchanged, temporary file removed |
| `Sync` | the file system cannot flush the file | target unchanged, temporary file removed |
| `Rename` | the target is a directory, the rename crosses devices, or Windows refuses to share the target | target unchanged, temporary file removed |
| `Link` | anything is at the path (`AlreadyExists`), or the file system has no hard links | nothing created, temporary file removed |
| `SyncDirectory` | the directory cannot be opened or synced | target holds the new bytes; after a power loss it may hold the old bytes, or no file after a create, never part of either |

A directory sync that fails with `EINVAL`, `ENOTSUP` or `ENOSYS` counts as
done, because some SMB and FUSE mounts
cannot sync a directory.

Why: ADR-0221.

## The temporary file's lifecycle

| Transition | Step | A crash here leaves | Recovery |
| --- | --- | --- | --- |
| absent to created | `open` with `O_CREAT \| O_EXCL` | an empty temporary file, target unchanged | the next write skips the taken name |
| created to kept bits (`Mode::Keep`) | `fchmod` | an empty temporary file | as above |
| created to written | `write_all` | a partial temporary file, target unchanged | as above |
| written to synced | `sync_all` | a full temporary file, target unchanged | as above |
| synced to renamed over the target | `rename` | the target with the new bytes; after a power loss before the directory sync, the old or the new bytes | none needed |
| synced to linked (`create_atomically`) | `link`, then the temporary name's removal | the target, and the temporary name until its removal; after a power loss, maybe no file | as above |
| any state to removed | a step after the create fails | a temporary file, when the removal itself fails | the next write skips the taken name |

Nothing removes a temporary file that a crash left.

Why: ADR-0221.

## Lock files

[Lock files](durable-files/locks.md) has its own page: locking a lock file, lock failures and the lock's lifecycle.

## Platforms

- Linux is tested on every pull request, and macOS on each push to `main`.
- On Windows, tested each night, the directory is not synced, because std
  cannot open a directory there without `FILE_FLAG_BACKUP_SEMANTICS`, and
  NTFS journals the rename. `mode` is ignored, and the file inherits its
  directory's access list.
- On Windows a lock file opens without `FILE_SHARE_DELETE`, so no process
  can remove it or rename another file over it while it is open. The
  identity check does not run, `still_current` returns true, and a
  symbolic link at the path is followed. The lock is mandatory there, so a
  read or write of the lock file fails while another handle holds it.
- Other Unix systems build and are untested. Network file systems are out
  of scope.

Why: ADR-0221, ADR-0222, ADR-0003.
