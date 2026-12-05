# crumbkit-durable

A program adopts this profile when it names `crumbkit-durable` in the
`[dependencies]` or `[build-dependencies]` of a package in its workspace.
crumbkit-durable replaces files and takes file locks so that a
crash or a second process cannot leave a file half written.

## lint

| ID | Group | Rule | Check |
| --- | --- | --- | --- |
| KIT-DUR-1 | `effects` | A file is replaced only through `crumbkit_durable::write_atomically`. Any other rename, copy or hard link, such as a move of a directory, carries `#[expect]` with a reason. | [baseline/clippy/crumbkit-durable.toml](../baseline/clippy/crumbkit-durable.toml) |
| KIT-DUR-2 | `concurrency` | A file lock is taken only through `crumbkit_durable::PathLock`, which waits with a deadline. | [baseline/clippy/crumbkit-durable.toml](../baseline/clippy/crumbkit-durable.toml) |

## Reasons

- KIT-DUR-1: `write_atomically` writes a temporary file beside the target,
  syncs it, renames it over the target and syncs the directory, so a reader
  sees the old file or the new one and never a mix. The fragment does not
  list the calls that write a file in place, such as `std::fs::write`;
  rust-standards' BASE-5 confines those to one module, which replaces a
  file through `write_atomically`.
- KIT-DUR-2: A lock taken without a deadline can wait forever on a process
  that hangs while it holds the lock.
