# crumbkit-usage

Local JSONL usage log recorder for crumbkit tools.

Call `crumbkit_usage::start()` (or `crumbkit_usage::start_under()` when the
tool installs its own signal handler) in `main` before parsing. Each run
appends one JSONL line to `<state_dir>/<tool>/usage.jsonl`. Set
`<TOOL>_USAGE_LOG=off` to disable logging.

Tools write to the shared JSONL format; external readers (such as `flightdeck`)
read `usage.jsonl` directly instead of mounting analytics subcommands in every
CLI binary.
