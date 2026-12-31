# crumbkit-durable

crumbkit-durable replaces or creates a file atomically, and locks a lock
file. A reader, a crash or a power loss finds the old bytes or the new,
never part of either. A lock has one holder at a time, on the file at the
path. The crate depends on no other crumbkit crate.

## Adding it

```toml
[dependencies]
crumbkit-durable = "0.5"
```

## Example

[`write_atomically`] takes the target, the bytes and a [`Mode`], and
[`PathLock::acquire`] a lock file and a deadline:

```rust
use std::time::{Duration, Instant};
use crumbkit_durable::{Mode, PathLock, write_atomically};

let dir = std::env::temp_dir().join(format!("crumbkit-durable-{}", std::process::id()));
std::fs::create_dir_all(&dir).unwrap();
let config = dir.join("config.toml");

let lock = PathLock::acquire(&dir.join("config.lock"), Instant::now() + Duration::from_secs(5)).unwrap();
write_atomically(&config, b"theme = \"dark\"\n", Mode::Umask).unwrap();
drop(lock);
assert_eq!(std::fs::read(&config).unwrap(), b"theme = \"dark\"\n");
std::fs::remove_dir_all(&dir).unwrap();
```

On Unix, `Mode::Private` gives the file `0600`, `Mode::Umask` `0666` less
the umask, `Mode::Executable` `0777` less the umask, and `Mode::Keep` the
old file's bits, exact only for the writer's one-link file.

## What it promises

[`write_atomically`] writes the bytes to a new temporary file beside the
target, syncs that file to disk, renames it over the target, and on Unix
syncs the target's directory, so the rename survives a power loss.
[`write_atomically_with`] takes the same steps with a `fill` closure that
writes the bytes in parts, and returns the closure's own error unchanged.
[`create_atomically`] links in place of the rename, so it fails with
`AlreadyExists` when anything is at the target.

A symbolic link at the target is never followed and never lends its
bits. [`link_target`] follows a path's symbolic links, at most 40, so a
write keeps a link. [`private_dir`] makes a missing directory and
checks it, on Unix for its owner and mode. [`read_capped`] reads a whole
file, failing past a size limit.

A failure returns a [`WriteError`] that names the failed step.
A failure before the directory sync leaves the target unchanged and removes
the temporary file. After a failed directory sync the target holds the
new bytes, but after a power loss may hold the old. A directory sync
that fails with `EINVAL`, `ENOTSUP` or `ENOSYS`, as on some SMB and FUSE
mounts, counts as done.

[`PathLock::acquire`] creates the lock file with `0600` when it is absent,
refuses a symbolic link and a file that another user owns on Unix, and
waits until the deadline while another holder has the lock. Once it holds
the lock, it checks on Unix that the file it locked is still the file at
the path, and opens the path again when another program replaced or removed
it. While no other program replaces or removes the file, two holders never
both hold different files. The crate never removes a lock file, and
[`PathLock::still_current`] tells a holder that another program did. A
failure returns a [`LockError`], which is `Busy` when the wait ends.
[`PathLock::waited`] says how long the acquire took.

The owner check applies to root too. Every acquire fails on a mount that
reports one owner for every file, such as NFS with `all_squash`, and for
root on NFS with `root_squash`. Keep lock files on a local file system.

## Platforms

Linux is tested per pull request, macOS per push to `main`, Windows
nightly.
On Windows the `Mode` is ignored, so the file inherits its directory's
access list, and the directory is not synced, because NTFS journals the
rename. A lock file there cannot be removed or replaced while it is open,
so the identity check does not run. Other Unix systems build but are
untested, and network file systems are out of scope.

The [durable files docs] describe the lifecycles, and [ADR-0221],
[ADR-0222], [ADR-0285], [ADR-0286], [ADR-0291], [ADR-0299], [ADR-0307] and
[ADR-0309] record why.

## License

Licensed under either of Apache License, Version 2.0 or MIT license at your
option.

[`write_atomically`]: src/write.rs
[`write_atomically_with`]: src/write.rs
[`create_atomically`]: src/create.rs
[`link_target`]: src/link.rs
[`private_dir`]: src/private_dir.rs
[`read_capped`]: src/read.rs
[`Mode`]: src/write.rs
[`WriteError`]: src/write.rs
[`PathLock::acquire`]: src/lock.rs
[`PathLock::still_current`]: src/lock.rs
[`PathLock::waited`]: src/lock.rs
[`LockError`]: src/lock.rs
[ADR-0221]: ../../docs/decisions/api/effects/durable/0221-the-durable-crate.md
[ADR-0222]: ../../docs/decisions/api/effects/durable/0222-a-path-lock-checks-its-file-is-still-at-the-path.md
[durable files docs]: ../../docs/behaviour/durable-files.md
