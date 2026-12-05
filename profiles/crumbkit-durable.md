# crumbkit-durable

A program adopts this profile when its workspace depends on
`crumbkit-durable`, which replaces files and takes file locks so that a
crash or a second process cannot leave a file half written.

## lint

| ID | Group | Rule | Check |
| --- | --- | --- | --- |
| KIT-DUR-1 | `effects` | A file is replaced only through `crumbkit_durable::write_atomically`, never by a rename, copy or hard link of the program's own. | [baseline/clippy/crumbkit-durable.toml](../baseline/clippy/crumbkit-durable.toml) |
| KIT-DUR-2 | `concurrency` | A file lock is taken only through `crumbkit_durable::PathLock`, which waits with a deadline. | [baseline/clippy/crumbkit-durable.toml](../baseline/clippy/crumbkit-durable.toml) |

## Reasons

- KIT-DUR-1: `write_atomically` writes a temporary file beside the target,
  syncs it, renames it over the target and syncs the directory, so a reader
  sees the old file or the new one and never a mix.
- KIT-DUR-2: A lock taken without a deadline can wait forever on a process
  that hangs while it holds the lock.
