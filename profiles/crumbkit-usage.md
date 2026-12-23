# crumbkit-usage

A program adopts this profile when it names `crumbkit-usage` in the
`[dependencies]` or `[build-dependencies]` of a package in its workspace.
crumbkit-usage keeps the program's usage log, one line per run in
`usage.jsonl` under the program's folder of the state directory, and gives
the commands that read it back.

## test

| ID | Group | Rule | Check |
| --- | --- | --- | --- |
| KIT-USE-1 | `effects` | `main` starts the usage log before it parses, with `crumbkit_usage::start`, or with `crumbkit_usage::start_under` when the program's own code ends it on a signal. | review of `main`, and the KIT-8 test, which finds the run's line |
| KIT-USE-2 | `interface` | The program mounts `self usage`, `self runs list`, `self runs export` and `self figures list` at those fixed paths below its root, with crumbkit-usage's argument types and documents. `self usage` takes its help leaf from `crumbkit_usage::self_usage_leaf!`. | `check_mounts`; `<tool> self usage --json --no-input`, `<tool> self runs list --json --no-input`, `<tool> self runs export --json --no-input` and `<tool> self figures list --json --no-input` each exit with 0 |

## Reasons

- KIT-USE-1: A log started after parsing misses every run that parsing
  refuses, and those runs show which commands and flags callers get wrong.
  A program that ends itself on a signal and also lets `start` take the
  signal has two handlers that race, and can end with no line.
- KIT-USE-2: cargo crumbkit's jobs read these four commands. Its "suggest
  guides from usage" job reads `self usage`, `self runs list` and
  `self runs export`; `cargo crumbkit tool-skill draft --usage` reads
  `self runs export`; and `cargo crumbkit weigh --usage` reads
  `self figures list`. A tool that lacks one cannot be read by the job
  that needs it. `self usage` names the log's file and the variable that
  turns the log off, so a user who finds the file learns what it is and
  how to stop it.
