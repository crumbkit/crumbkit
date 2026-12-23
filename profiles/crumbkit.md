# crumbkit

A program adopts this profile when it names `crumbkit` in the
`[dependencies]` or `[build-dependencies]` of a package in its workspace.
The profile also covers `crumbkit-derive`, which crumbkit's `derive` feature
brings, and `crumbkit-test`, whose checks the rules below name.
[docs/standards/adoption.md](../docs/standards/adoption.md) says how a
repository adopts the profiles.

## test

| ID | Group | Rule | Check |
| --- | --- | --- | --- |
| KIT-1 | `interface` | The program mounts crumbkit's built-in `commands list`, `schemas list` and `schemas show` at their fixed paths below its root, with crumbkit's argument types and documents, so a program that reads tools can load it. | `check_mounts`; the queries `COMMANDS_LIST`, `SCHEMAS_LIST` and `SCHEMAS_SHOW` of `crumbkit::queries`, `<tool> commands list --json --full --all --no-input`, `<tool> schemas list --json --full --all --no-input` and `<tool> schemas show --json --no-input -- <id>...` for every id that `schemas list` names, at most 100 ids a call, each exit with 0; `flightdeck open <tool>` loads the tool |
| KIT-2 | `interface` | `main` parses with `crumbkit::parse` and prints every result through `crumbkit::finish`, or through `crumbkit_child::hand_over` for a command that hands the terminal to another program. Every command prints a crumbkit `Document`, and a `list` command returns a `Listing` paged by `Page`. | `check_help`, `check_document_ids`, `check_listings` |
| KIT-3 | `errors` | Every failure implements crumbkit's `Failure`, preferably with `#[derive(Failure)]`, so it has a stable `Code` and a `Recovery` that names the next step. A code's area is a noun from the domain, never a module name or a verb. | `check_recoveries`, `check_twins`, and review of each new code's area |
| KIT-4 | `interface` | Each JSON document's schema is pinned in a golden file. Under one released version a document may gain an optional field, and its shape changes in no other way. A document whose readers refuse unknown fields does not change at all under its version. An intended break has a dated entry with its reason in the check's ignore file. | `check_schema_goldens`, `check_released_shapes` |
| KIT-5 | `interface` | The program's `Help` gives every visible `Leaf` an example, its effects and its document. Every command that changes something declares its effects and takes `--dry-run` and `--yes` where crumbkit puts them. | `check_help`, `check_effects`, `check_examples` |
| KIT-6 | `testing` | The program's tests run every crumbkit-test check that applies to it, through `crumbkit_test::conventions!` or by calling each `check_*` function. Each opt-out is an `Allow` with a reason, and `check_opt_outs` pins the list in a golden file. | the crumbkit-test checks, and `check_opt_outs` |
| KIT-7 | `dependencies` | The adoption map's `profiles` name every crumbkit crate that has a profile and that a package of the workspace names in its `[dependencies]` or `[build-dependencies]`, and no other crate. A crate that only another crate brings in, or that only `[dev-dependencies]` names, does not count. | in `cargo metadata --format-version 1 --no-deps`, each workspace package's `dependencies` entries whose `kind` is `null` or `"build"`, compared by name with the map's `profiles` |
| KIT-8 | `interface` | Every binary that the repository releases keeps a crumbkit-usage log: its `main` starts the log, so each run appends one line to `usage.jsonl` in the tool's folder of the state directory. A binary that cannot keep the log records an exception in the adoption map with its reason. | a test that runs each released binary once with `XDG_STATE_HOME` set to a temporary folder and reads exactly one line from `<folder>/<tool>/usage.jsonl` |
| KIT-9 | `concurrency` | Every child process that the program starts has a time limit, or the code says why it has none. A start outside `crumbkit_process::run` and `crumbkit_child::hand_over` carries an `#[expect]` or `#[allow]` whose reason starts with `no limit: <why>` or `own limit: <how>`. A function that builds `RunOptions::new()` or `RunOptions::default()` calls `.deadline(` in its body, or the comment directly above the statement starts with `// no limit: <why>`. | `check_process_starts`, which `conventions!` runs on the package's `src/`; it cannot see options passed between functions, a deadline on one branch only, a far-off deadline, another type's `deadline` method, or options built by a macro or under another name |

## Reasons

- KIT-1: A program that reads tools, such as flightdeck, learns a tool from
  these three commands, and refuses a tool that lacks one.
  `check_mounts` checks the paths of the commands a tool mounts, but passes
  a tool that mounts none, so the run of each command is the check.
- KIT-3: An agent recovers from a failure by matching its code and running
  the next step that the failure names.
- KIT-6: Each check fails with every problem it finds, so a new program can
  turn the checks on one at a time. An opt-out that excuses nothing fails its
  check, so opt-outs disappear with the commands they covered.
- KIT-7: A repository takes a crate's rules when it takes the crate, so a
  map that misses a crate also misses its rules.
- KIT-8: The usage log is how a tool's author and agents learn which
  commands fail and which flags nobody uses, and cargo crumbkit and
  flightdeck read it. The rule sits in this profile because a tool without
  crumbkit-usage never adopts the crumbkit-usage profile under KIT-7, so a
  rule there could not reach the tools that lack the log.
- KIT-9: clippy accepts any reason on the `#[expect]` of a process start,
  so a build or a tool run shipped with no deadline and no output limit.
  The mark makes each run without a limit a claim that review can read and
  search for.
