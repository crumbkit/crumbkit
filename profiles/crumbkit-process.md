# crumbkit-process

A program adopts this profile when its workspace depends on
`crumbkit-process`, which runs another program whose output the program
reads.

## lint

| ID | Group | Rule | Check |
| --- | --- | --- | --- |
| KIT-PROC-1 | `effects` | A child process whose output the program reads runs only through `crumbkit_process::run`, which reads its output within byte limits and a deadline and reaps it. The program builds the `Command` and never spawns or waits on it itself. | [baseline/clippy/crumbkit-process.toml](../baseline/clippy/crumbkit-process.toml) |

## Reasons

- KIT-PROC-1: A child spawned by hand can fill a pipe and block forever, run
  past any deadline, or leave its own children running after it ends.
  `crumbkit_process::run` stops the child and its descendants together and
  never signals a process id that another process may have taken.
