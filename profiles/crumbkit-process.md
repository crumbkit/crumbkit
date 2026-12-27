# crumbkit-process

A program adopts this profile when it names `crumbkit-process` in the
`[dependencies]` or `[build-dependencies]` of a package in its workspace.
crumbkit-process runs another program within byte limits and a deadline.

## lint

| ID | Group | Rule | Check |
| --- | --- | --- | --- |
| KIT-PROC-1 | `effects` | Every child process starts through `crumbkit_process::run`, or through `crumbkit_child::hand_over` for a command that hands the terminal to another program. The program builds the `Command` and never spawns or waits on it itself. Any other start carries `#[expect]` with a reason. Test code, such as a test that runs the built binary, needs no `#[expect]` for `spawn`, `status` or `output` when its crate root carries the line of rust-standards' BASE-5, and still needs one where it names the `Child` type. | [baseline/clippy/crumbkit-process.toml](../baseline/clippy/crumbkit-process.toml) |

## Reasons

- KIT-PROC-1: A child spawned by hand can fill a pipe and block forever, run
  past any deadline, or leave its own children running after it ends.
  `crumbkit_process::run` stops the child and its descendants together and
  never signals a process id that another process may have taken.
