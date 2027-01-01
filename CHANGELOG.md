# Changelog

This file records the notable changes to the published crumbkit crates. The
format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and
the crates follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.12.0](https://github.com/crumbkit/crumbkit/compare/v0.11.0...v0.12.0) - 2027-01-01

### Breaking

- Workspace slimmed from 16 crates to 9 focused crates:
  - Removed `crumbkit-aliases`, `crumbkit-markdown`, `cargo-crumbkit`, and `crumbkit-client`.
  - Folded `crumbkit-signal` into `crumbkit-process` as `crumbkit_process::is_signal_ignored` (renamed from `crumbkit_signal::is_ignored`), `crumbkit-value` into `crumbkit-codes::text_type!`, and `crumbkit-child` into `crumbkit::child` (behind the `child` feature).
- crumbkit-usage: kept as a lean local JSONL usage recorder (`start`, `start_under`, `log_path`, `extend`, `context`, `lock_waited`, `Extension`, `Facts`, `Key`, `Label`), and removed the four `self *` subcommands (`self usage`, `self runs list`, `self runs export`, `self figures list`), the analytics report engine, and the checked-in `usage-v1.json` record schema. Tools no longer mount `self` subcommands; external readers read `~/.local/state/<tool>/usage.jsonl` directly.
- crumbkit-test: replaced the 22-check golden/opt-out/convention framework (and the `contracts` feature) with fast, direct structural checks: `check_cli(command, tool)`, `check_mounts(command, tool)`, `check_document_ids(command, tool)`, `check_names(command)`, `check_listings(command, skip: &[&str])`, `check_skill(command, markdown)`, and opt-in `check_released_shapes`. `check_skill` verifies embedded `SKILL.md` fenced shell examples in-process against the clap `Command`, replacing `cargo crumbkit tool-skill check`.
- crumbkit-clock: removed global free functions (`now`, `wall`, `pause`, `timestamp`, `since`, `left`, `deadline_in`); `since`, `left`, and `deadline_in` are now default methods on the `Clock` trait. Tools that do not need injectable time call `std::time` and `jiff` directly.
- crumbkit: removed dynamic output byte-budgeting (`Run::budget`, `Run::DEFAULT_BUDGET`, `Run::room`, `Room`, `tool::Output::budget`, `Document::always_print_first`, `Document::get_always_print_first`, `codes::OUTPUT_OVER_BUDGET`, and `cut` in listing/list envelopes). **Schema upgrade note:** removing the optional `cut` property from `v1` listing/list document envelopes is reported as a breaking schema change by `check_released_shapes`; adopters checking frozen `v1` schemas need to add an entry to `released-breaks.json` or refresh their frozen schemas on upgrade.
- crumbkit: simplified `Batch::new(keys)` to take only the keys (dropping unused command/arg/left-out rerun parameters and `Batch::left_out`).
- crumbkit: removed `completion::install` and `completion::check` (including `COMPLETION_INSTALL`, `COMPLETION_CHECK`, `CompletionInstall`, `CompletionCheck`, `InstallRow`, `CheckRow`, `codes::SHELL_NO_DIRECTORY`, and the optional `crumbkit-durable` dependency), keeping `completion::print` (`COMPLETION_PRINT`, `CompletionPrint`, `Script`) and `complete`.
- crumbkit: removed the `interrupt` feature (`interrupt::*`, `codes::RUN_INTERRUPTED`) and 0-caller / single-caller modules (`Elapsed`, `Size`, `Quoted`, `QuotedPath`, `Lazy`, `reach`, `Bytes`, `Headed`, `Leaf::headed`, `Stream`, `Streaming`, `Leaf::stream`, `stream`, `stream_to`, `queries`, `help::Topic`, `help::Scope`/`Help::aliases`, and `Printed::Topic`). Kept `Prose`, `Batch`, `Lines`, `Step`, `Children`, `Age`, `parse_duration`, `toml_problem`, `files`, `commands`, `schemas`, `agent`, `events`, and `trace`.

### Added

- crumbkit-clock: `Deadline` holds the instant by which work must end,
  with `after`, `at`, `left`, `passed`, `earlier` and `instant`.
- crumbkit-clock: `Moment` reads both clocks, and `age_at` is never smaller
  than the monotonic time elapsed, even when the wall clock is set back.
- crumbkit-clock: the `task` feature adds `task::serving`, its `Serving`
  future and `task::remaining`, which bound a request's async calls by its
  deadline on any executor.

### Fixed

- crumbkit-skills: `skills install` leaves a file that something else writes
  at the path between its read and its write, and reports the row as skipped.

## [0.11.0](https://github.com/crumbkit/crumbkit/compare/v0.10.0...v0.11.0) - 2026-12-31

### Breaking

- crumbkit: pickers are removed: `crumbkit::pick`, `Tool::picker`,
  `Tool::get_picker`, `Leaf::choices`, `Leaf::get_choices`,
  `Observer::picked` and `Printed::Failure`. A missing required argument is
  always refused. `NoInput` stays.
- crumbkit: `Expect` and `fetch_each` are removed.
- crumbkit-test: `Rule::Expect` and `Rule::ExpectFlag` are removed, so
  delete any opt-out that names them.
- crumbkit: `complete_to`, `complete_with`, `complete_with_words` and
  `declare_completion_variable` are private. `complete` is unchanged.
- crumbkit: help's `Writes:` line no longer says "without a version check",
  and the `expect` field of a command's `writes` object in `commands list`
  is always `false`.
- crumbkit: a text cell prints a list as `a, b`, a map as `a=1, b=2` and an
  empty one as `-` in place of JSON, through a pipe too. Scripts read the
  values from `--json`, which does not change ([behaviour/output/cells]).
- crumbkit-derive: a row that flattens a type now writes `empty_cell`, so it
  needs the crumbkit of the same release ([behaviour/output/cells]).
- cargo-crumbkit: the 0.10.0 schema of `crumbkit/tool-skill-draft/v1`
  rejects the new section value `lists`, so a program that validates the
  document against that schema must change to accept `lists`.

### Added

- cargo-crumbkit: `tool-skill draft` writes a `lists` paragraph about
  `commands list` and `schemas list` into a file that marks it, and fails
  with `crumbkit::skill::version_skew` or `version_unknown` when the tool's
  crumbkit is not one the wording describes ([behaviour/help/skill-draft]).
- cargo-crumbkit: the `crumbkit/tool-skill-draft/v1` document has a new
  section value, `lists`.
- crumbkit: `TEXT_ROWS`, the most rows that a listing's default text
  prints, is public.
- crumbkit: `Row::empty_cell`, or `#[row(empty = "none")]` with the derive,
  gives a column a word for its empty cells. The table then always prints the
  column, and `null` still shows `-` ([behaviour/output/cells]).

## [0.10.0](https://github.com/crumbkit/crumbkit/compare/v0.9.6...v0.10.0) - 2026-12-30

### Added

- crumbkit: `Row::TEXT_COLUMNS`, or `#[row(text)]` with the derive, names the
  columns of the default text apart from those of `--json`. `--long` adds the
  others, and no JSON changes ([behaviour/output/text-columns]).
- crumbkit-test: `check_help` fails a text column that is not a documented
  field, and text columns that leave out the problem or warning column.
- crumbkit-derive: a row that flattens a type now writes `TEXT_COLUMNS` and
  calls the hidden `crumbkit::__text_columns`, so it needs the crumbkit of
  the same release ([behaviour/output/text-columns]).

### Changed

- crumbkit: the text table leaves out a column whose cells are all empty: an
  empty string, `[]` or `{}`, as it already did for `null`. `--fields` and
  `--json` still hold it ([behaviour/output]).
- crumbkit: at a terminal that allows colour, the problem cell of each row
  that reports a problem is bold red without a `Row::cell_style`
  ([behaviour/output/styles]).
- crumbkit: at a terminal, a failure's `error:` label is bold red, its
  commands are bold and its `code:` line is dim, and the commands under
  `Next:` are bold. Pipes receive the same text as before, unless
  `CLICOLOR_FORCE` is set ([behaviour/output/styles]).
- crumbkit: `Sink::styled_errors(true)` also styles failures and `Next:`
  lines, and a sink from `Sink::standard` follows the terminal for them
  ([behaviour/output/styles]).

### Fixed

- crumbkit: a table's cells carry their styles at a terminal also when clap
  is built without its `color` feature ([behaviour/output/styles]).

## [0.9.6](https://github.com/crumbkit/crumbkit/compare/v0.9.5...v0.9.6) - 2026-12-29

### Changed

- crumbkit-process profile: KIT-PROC-1 lets test code start a child without
  a `disallowed_methods` `#[expect]` when its crate root carries the line of
  rust-standards' BASE-5. Test code that names the `Child` type still needs
  a `disallowed_types` `#[expect]`.
- crumbkit: when a listing holds rows of a source with more rows, its
  problem and warning notes say they count the rows fetched, as in `1 of the
  rules fetched reports a problem`.

## [0.9.5](https://github.com/crumbkit/crumbkit/compare/v0.9.4...v0.9.5) - 2026-12-27

### Changed

- crumbkit: the default text of `schemas list` and `commands list` ends at
  its last row or its count line, without the `Next:` step or the exit-codes
  note. `--all`, `--long`, `--fields` and a typed `--limit` still print
  them.

## [0.9.4](https://github.com/crumbkit/crumbkit/compare/v0.9.3...v0.9.4) - 2026-12-27

### Added

- crumbkit-test: `check_screen` (`Check::Screen`) fails an example whose
  default text prints more than 22 rows of 80 columns. It also fails a list
  of rows, a listing without `Page`, and a listing without the count line.
  `Rule::OneScreen` excuses a command ([behaviour/checks]).

### Changed

- crumbkit: a listing's text prints at most 20 rows unless the caller typed
  `--limit` or `--all`, on commands that take them, and a count line after
  the rows names the command for the rest ([behaviour/output/listings]).
- crumbkit: `schemas list` prints one id per line, and `--long` the full
  table; `commands list` prints one row per top-level group, and `--all`
  one row per command.
- crumbkit: the help of `--limit` says how many rows text prints without
  it, and `Listing::bounded` no longer changes the listing, because the
  count line names no bound.
- crumbkit-usage: `self usage` takes `--limit` and `--all`, and its `--json`
  prints the first 25 rows with the total unless the caller types `--all`.

## [0.9.3](https://github.com/crumbkit/crumbkit/compare/v0.9.2...v0.9.3) - 2026-12-27

### Added

- crumbkit-clock: a new crate that reads the monotonic clock and the wall
  clock, with saturating elapsed times and deadlines, so a tool needs no
  clock module of its own ([behaviour/clock]).
- crumbkit-clock: the `Clock` trait and `SystemClock`, and `ManualClock`
  behind the `testing` feature, which stands still until a test advances it
  ([behaviour/clock]).
- crumbkit-value: a new crate whose `text_type!` macro writes the
  conversions of a text type that only a check builds, keeping the type's
  own error ([behaviour/text-types]).

## [0.9.2](https://github.com/crumbkit/crumbkit/compare/v0.9.1...v0.9.2) - 2026-12-26

### Added

- crumbkit: `hex(bytes)` and `line_of(text, offset)`, and behind the new
  `toml` feature `toml_problem(text, error)`, which puts a toml parse error
  and its line and column in one line.
- crumbkit: `parse_duration(text)` reads lengths of time such as `1h 30m`,
  and `Size` parses sizes such as `1.5GiB` and prints them as `1.5 GiB`.
- crumbkit-process: `ChildFinished::ended()` counts an exit as over the
  limit when a stopping stream passed its limit, and `Status::exit_status()`
  gives the standard library's exit status.
- crumbkit-process: the `git` feature's `Git` runs git with byte limits,
  a deadline when the caller sets one, and variables that make git's and
  ssh's password questions fail at once. They replace any of the same name
  passed through `Git::env`.
- crumbkit-durable: `link_target(path)` follows a path's symbolic links, at
  most 40, to the file a write should replace to keep the link.
- crumbkit-durable: `private_dir(path)` makes a directory when it is
  missing, then checks it. It refuses anything that is not a directory, a
  link included, and on Unix a directory that another user owns or that
  others can use.
- crumbkit-durable: `read_capped(path, most)` reads a whole file and fails
  with `FileTooLarge` when it holds more than `most` bytes, reading at most
  one byte past the limit.

## [0.9.1](https://github.com/crumbkit/crumbkit/compare/v0.9.0...v0.9.1) - 2026-12-25

### Added

- crumbkit-durable: `create_atomically(path, bytes, mode)` creates a whole
  new file, and fails with `AlreadyExists` when anything is at the path.
- crumbkit-usage: `SELF_USAGE_EXAMPLES`, `SELF_FIGURES_LIST_EXAMPLES`,
  `SELF_RUNS_LIST_EXAMPLES` and `SELF_RUNS_EXPORT_EXAMPLES` give a tool the
  usage log commands' help examples, so it no longer copies them.

### Changed

- crumbkit-test: The `recoveries/prose-command` check of `check_recoveries`
  also matches a command whose options come before the subcommand, such as
  "run `shelf -C dir books list`", and a tool name written with a capital
  letter at the start of a sentence.
- cargo-crumbkit: The skill's audit table lists crumbkit-client's readers
  and `run_tool`, and an audit reports code that reads another crumbkit
  tool's `--json` output with its own serde types.

## [0.9.0](https://github.com/crumbkit/crumbkit/compare/v0.8.1...v0.9.0) - 2026-12-24

### Breaking

- crumbkit-durable: `Mode` is `#[non_exhaustive]`, so a `match` on it needs
  a wildcard arm.
- crumbkit: `ToolName::document` is no longer `const`, because it now lives
  in crumbkit-codes and takes crumbkit's `Document` through a trait. A call
  in a `const` item moves into a function.
- crumbkit: the type parameter of `ToolName::document` is now the whole
  document's type, so a call that names the data's type, such as
  `name.document::<Vec<Book>>(doc)`, no longer compiles. Leave the type
  parameter out.

### Added

- crumbkit-durable: `Mode::Keep` keeps the old regular file's permission
  bits without its special bits, exactly when the process's user owns it
  and it has one link, otherwise less the umask. With no regular file there, it gives
  `0666` less the umask.
- crumbkit-durable: `Mode::Executable` gives the new file `0777` less the
  umask.
- crumbkit-durable: `write_atomically_with(path, mode, fill)` replaces a
  file with the bytes that `fill` writes into the temporary file in parts,
  and returns `fill`'s value or its own error.
- crumbkit-codes: a new crate holds `Failure`, `Error`, `Recovery`, `Code`,
  `Call`, `Field`, `Shown` and `ToolName` without clap, so a library crate
  returns typed failures without building a command-line parser.
- crumbkit-codes: the `derive` feature adds `#[derive(Failure)]`, which a
  library uses with `#[failure(crate = ::crumbkit_codes)]`. crumbkit
  re-exports every item at its old path, so a tool's imports stay the same.
- crumbkit: `CallError::Unrenderable` names a call that this crumbkit
  cannot render, because it came from a newer crumbkit-codes. Before, such a
  call was reported as a missing subcommand.

## [0.8.1](https://github.com/crumbkit/crumbkit/compare/v0.8.0...v0.8.1) - 2026-12-24

### Added

- crumbkit-markdown: the public `commands` module reads a whole
  `<tool>/commands-list/v1` document with `CommandsList::read`, which holds
  each command's path as its words and each argument's kind as a flag or a
  positional argument, and names why it refuses a document in `ReadError`.

### Fixed

- crumbkit-markdown and cargo-crumbkit refuse a commands-list/v1 document
  whose component is another tool's.
- cargo-crumbkit: `weigh`, `tool-skill check` and `tool-skill draft` refuse
  a commands-list/v1 document that is one page of a longer listing, is
  marked truncated or has no total. Before, `weigh` could weigh only part
  of a tool's commands.
- cargo-crumbkit: a tool whose `commands list` prints a document that the
  reader refuses fails with the new `crumbkit::tool::commands_list_refused`,
  which names why. Before, it failed with `no_commands_list`, whose hint
  says to add a `commands list` command that the tool already has.

## [0.8.0](https://github.com/crumbkit/crumbkit/compare/v0.7.1...v0.8.0) - 2026-12-23

### Breaking

- crumbkit-test: `conventions!` runs `check_released_shapes`, which fails a
  JSON document that differs from its last released schema in more than a
  new optional field, or that has no frozen copy under `tests/released/`.
- crumbkit-test: To upgrade, copy `tests/golden/schemas/` at the last release
  tag into `tests/released/`, and list newer ids under `unreleased` in
  `tests/released-breaks.json`. An intended break takes a dated entry there.
- crumbkit-test: Add `RELEASED_SHAPES=freeze cargo test released` to your
  tool's release steps, and commit the files that it changes under `tests/`
  before each release. It writes the frozen copies that the check compares
  later schemas with.
- crumbkit-test: To opt a tool out of the check, call `Suite::skip` with
  `Check::ReleasedShapes` and the reason.
- crumbkit-test: The `crumbkit` profile's KIT-4 now asks for the check, and
  docs/behaviour/schemas/commands says what it compares.
- crumbkit-test: `check_recoveries` fails a declared code's failure whose
  message holds a caller's value or a path that no field carries, or that
  has no message. A `FailureReader` passes it with the new
  `ReadFailure::with_message`, or an opt-out names the command.

### Added

- crumbkit: an argument entry of `commands list` has `value_optional: true`
  for a flag that may be written without its value, such as
  `--stalled [<true|false>]`.

### Fixed

- cargo-crumbkit: `tool-skill check` accepts a flag whose value is optional
  when a line writes it alone, and reads a quoted string over several lines
  of a fenced block as one command line.
- cargo-crumbkit: a failed build's next step is a typed `cargo build` program
  step, and the tool's command lines that failures print quote each word that
  a shell would split, such as a `--log` path with a space.

## [0.7.1](https://github.com/crumbkit/crumbkit/compare/v0.7.0...v0.7.1) - 2026-12-23

### Changed

- crumbkit's standard index now lists KIT-9 in the `concurrency` group, and crumbkit's own adoption map takes the 0.7.0 standards. No crate changes behaviour.

## [0.7.0](https://github.com/crumbkit/crumbkit/compare/v0.6.19...v0.7.0) - 2026-12-23

### Breaking

- crumbkit-test: `conventions!` runs `check_process_starts`, which fails a
  child process start whose `#[expect]` reason starts with neither
  `no limit:` nor `own limit:`, and a `RunOptions` with no deadline and no
  `// no limit:` comment above it.
- crumbkit-test: The failure names the file and line, and the repair is one
  line. The `crumbkit` profile gains the rule as KIT-9, and
  docs/behaviour/checks/process-starts says what the check cannot see.
- crumbkit-test: `check_recoveries` fails a failure with a declared code
  whose hint, `after` repair or `none` reason writes the tool's own command,
  such as "run `shelf books list`". A typed `Recovery::Run` replaces it, or
  an opt-out from `recoveries/prose-command`.

## [0.6.19](https://github.com/crumbkit/crumbkit/compare/v0.6.18...v0.6.19) - 2026-12-23

### Fixed

- crumbkit: On Unix, `interrupt::install` leaves alone SIGINT or SIGTERM
  when the tool started with it ignored, as a background job of a script
  does. Such a tool used to end on a Ctrl-C meant for the foreground job.
- crumbkit-process: With the `forward` feature, a child that another
  waiter reaped leaves the forwarder's list. A later SIGINT, SIGTERM or
  SIGHUP used to signal the process group that had its id.
- crumbkit-test: `check_help` now fails an example with `--fields` but no
  `--json` on a headed document, or with two view flags that cannot work
  together, also on a tool that declares only some view flags. Both used to
  pass.

## [0.6.18](https://github.com/crumbkit/crumbkit/compare/v0.6.17...v0.6.18) - 2026-12-23

### Fixed

- cargo-crumbkit: A `cargo build` that runs longer than 60 minutes or
  prints more than 256 MiB fails with `crumbkit::tool::build_timed_out` or
  `build_output_limit`. It used to hold cargo crumbkit until someone
  stopped it.
- cargo-crumbkit: A run of the tool's binary that takes longer than 60
  seconds or prints more than 16 MiB fails with
  `crumbkit::tool::run_timed_out` or `run_output_limit`.
- cargo-crumbkit: Ctrl-C now also stops the build and the tool's run.

## [0.6.17](https://github.com/crumbkit/crumbkit/compare/v0.6.16...v0.6.17) - 2026-12-23

### Breaking

- crumbkit-test: `check_schema_goldens` fails after the upgrade when a row
  has a field that is not a column, or a column that the row type leaves
  out when it is empty. The failure names each missing file (ADR-0281).
- crumbkit-test: To fix that failure, run `SNAPSHOTS=overwrite cargo test`
  and commit the new files. They are in the `full` folder inside the tool's
  schema golden directory, such as `tests/golden/schemas/full/`.
- crumbkit-test: That upgrade changes no existing golden file and no
  document that the tool's own commands print (ADR-0281).

### Added

- crumbkit: `schemas show --json --full` prints `full_schema`, the schema of
  a command's `--json --full` output, which requires every field that the
  output always holds. It is null when `schema` already describes that
  output (ADR-0281).
- crumbkit: `schemas::full_document_schema`, `Served::full_schema` and
  `LeafDocument::full_document_schema` return that schema (ADR-0281).

### Fixed

- crumbkit-process: On Unix, a copy function that blocks past the drain
  grace no longer loses the end of the output. At the drain deadline each
  reader takes what its pipe already holds, without waiting, up to 1 MiB.

## [0.6.16](https://github.com/crumbkit/crumbkit/compare/v0.6.15...v0.6.16) - 2026-12-23

### Breaking

- crumbkit-usage: Each tool's own `<TOOL>_USAGE_LOG` variable now turns
  its usage log off, with the same values as before. `CRUMBKIT_USAGE_LOG`
  turns off only the log of a tool named `crumbkit`, and other tools do
  not read it as an alias (ADR-0280).
- crumbkit-usage: The variable's name is the tool's name in capitals, with
  each `-` written as `_`, followed by `_USAGE_LOG`, such as
  `SHELF_USAGE_LOG` for `shelf` and `MY_TOOL_USAGE_LOG` for `my-tool`.
- Upgrading: a person who set `CRUMBKIT_USAGE_LOG=off` gets each tool's
  usage log back when the tool upgrades to this release. To keep a tool's
  log off, set the tool's own variable, such as `SHELF_USAGE_LOG=off`,
  before upgrading it.
- cargo-crumbkit keeps `CRUMBKIT_USAGE_LOG` as its switch and has no usage
  log of its own, because its `main` does not start one.
- crumbkit-usage: A tool that sets `Help::root` gets its switch named
  from the root's last word, such as `crumbkit`, and its log's folder from
  clap's root command, such as `cargo`. `self_usage_leaf!` writes wrong
  notes for that tool.
- crumbkit-usage: `parse` now reads the switch, so `start` installs the
  observer and the signal thread even when the log is off (ADR-0280).
- A tool's author must change any documentation of the tool that names
  `CRUMBKIT_USAGE_LOG` to name the tool's own variable.
- A tool that clears the environment before it starts a child crumbkit
  tool must now pass that child's own `<TOOL>_USAGE_LOG` variable to keep
  the child's log off. Passing `CRUMBKIT_USAGE_LOG` no longer does.
- The `crumbkit` profile gains KIT-8: every binary that a repository
  releases keeps a usage log. A binary meets it with
  `let _log = crumbkit_usage::start();` as the first line of `main`.
- A binary whose own code ends it on a signal meets KIT-8 by starting the
  log with `crumbkit_usage::start_under` instead of `start`, as KIT-USE-1
  says.
- A binary that cannot keep the log records an `[[exception]]` for KIT-8,
  with its reason, in the repository's adoption map.

### Added

- The new `crumbkit-usage` profile holds KIT-USE-1, `main` starts the log
  before it parses, and KIT-USE-2, the tool mounts its four `self` usage
  commands.
- crumbkit-usage: `self_usage_leaf!` gives `self usage` help notes that
  name the log's file and the tool's variable, and fails the build when
  the variable does not match the tool's name (ADR-0280).
- cargo-crumbkit: `tool-skill check --installed <NAME>` checks skills
  against installed tools on `PATH`, with `--short-form` and
  `--skip-group` for dispatched plugin commands (ADR-0279).

### Changed

- crumbkit, crumbkit-usage: Three schema descriptions that a tool prints
  no longer name the library.
- cargo-crumbkit: `tool-skill check` follows links to folders and skips
  names that start with `.` (ADR-0279).
- cargo-crumbkit: Under a command whose subcommands have dotted names,
  `tool-skill check --bin` now fails a missing dotted word such as
  `lint.gone`, which used to pass (ADR-0279).

## [0.6.15](https://github.com/crumbkit/crumbkit/compare/v0.6.14...v0.6.15) - 2026-12-22

### Added

- crumbkit-process: `Scope::Session` runs a child that calls `setsid`,
  such as a sandbox launcher. Each signal reaches the child and, after its
  `setsid`, the group that it leads. On Windows it behaves as
  `Scope::Group` (ADR-0278).

## [0.6.14](https://github.com/crumbkit/crumbkit/compare/v0.6.13...v0.6.14) - 2026-12-22

### Added

- crumbkit-process: `Capture::secret(limit)` keeps a stream in one cleared
  buffer that never grows, `ChildFinished::into_secret_stdout` and
  `into_secret_stderr` return it without copying, and its `Debug` output
  hides the bytes (ADR-0276).

### Fixed

- crumbkit-process: Each output reader clears its chunk buffer after every
  read, and every `Captured` clears its bytes when it drops (ADR-0276).

## [0.6.13](https://github.com/crumbkit/crumbkit/compare/v0.6.12...v0.6.13) - 2026-12-21

### Added

- crumbkit-signal: A new crate whose `is_ignored` tells whether the process
  ignores a signal. It holds crumbkit's only unsafe code, one read-only
  `sigaction` call (ADR-0273).

### Fixed

- crumbkit-process: The `forward` feature leaves alone a signal that the tool
  started with ignored, so a tool started with nohup keeps running when it
  receives SIGHUP, and so do its children.
- crumbkit-usage: The usage log leaves alone SIGINT or SIGTERM when the tool
  started with it ignored.

## [0.6.12](https://github.com/crumbkit/crumbkit/compare/v0.6.11...v0.6.12) - 2026-12-19

### Added

- crumbkit-usage: Setting `CRUMBKIT_USAGE_LOG` to `off`, `0` or any value
  other than `1`, `on`, `true` or `yes` turns the usage log off in every
  tool. The run then writes no line and creates no file or directory
  (superseded by ADR-0280).

## [0.6.11](https://github.com/crumbkit/crumbkit/compare/v0.6.10...v0.6.11) - 2026-12-19

### Added

- crumbkit: `Lines` is the text of a note or a question. A string is one line,
  and `Lines::new` takes a list of lines. A note still takes every type that
  it took before (ADR-0271).
- crumbkit: `Run::confirm_lines` and `Run::confirm_lines_to` ask a question of
  several lines. `Run::confirm` and `Run::confirm_to` still take `&str`.
- crumbkit: `escaped` returns text as a table cell shows it, with control
  characters, format characters and line and paragraph separators as escapes
  such as `\n` and `\u{200b}`.
- crumbkit-test: `check_shell_words` reads printed command lines back through
  sh, bash, zsh and fish, and fails when a shell reads other words than the
  test expects or writes to standard error. It exists only on Unix.
- crumbkit-test: `EVERY_SHELL_VARIABLE` names `CRUMBKIT_EVERY_SHELL`. When it
  is set, a missing bash, zsh or fish fails `check_shell_words`. Without it,
  the check leaves that shell out. sh must always be installed.

### Changed

- crumbkit: notes, questions, listing descriptions and next steps print their
  characters as a table cell does, so a line feed prints as `\n`. A note's or
  a question's line that starts with `Next:` or another label prints after
  `note:` (ADR-0271).
- crumbkit: when the tool's command contains a character that `escaped`
  replaces, crumbkit omits the command from text output and keeps it in JSON.
  Text output says how many next steps appear only in `--json`.
- crumbkit: `help::quote` writes a value's single quotes and backslashes
  outside the quoted parts, as `\'` and `\\`, and quotes a value that starts
  with `=` or `%`. sh, bash, zsh and fish each read the result as one word.
- crumbkit: every command line that crumbkit builds quotes each value with
  `help::quote`, and a `Call::help` quotes each word of its path in the same
  way.
- crumbkit: when `Call::all` fills a call with a JSON object or list value,
  text output omits the command and JSON includes the call.
- crumbkit: when a recovery's command line holds a backtick, text output
  omits the command, as for a line feed or another control character, and
  JSON includes the call.

### Fixed

- crumbkit-process: on Windows, a run ends its job and returns when its child
  exits. Since 0.6.5 it waited for every process the child left. After the
  child exited, a deadline returned `TimedOut`, cancellation returned
  `Stopped(Cancelled)`, and the `RunOptions::overdue` report ran.
- crumbkit: text output prints U+2028 and U+2029, the line and paragraph
  separators, as `\u{2028}` and `\u{2029}` wherever it escapes a format
  character, such as in a table cell or a failure's message.
- crumbkit: JSON strings, prose results and bytes keep both characters. A step
  or a recovery that runs another program gives no command when an argument
  holds one of them, in text and in JSON (ADR-0268).

## [0.6.10](https://github.com/crumbkit/crumbkit/compare/v0.6.9...v0.6.10) - 2026-12-14
### Added

- crumbkit: `crumbkit::agent::detect` returns the coding agent that runs the
  tool, with its id and session, from the reads that decide whether a person
  can answer a question. A tool that depends on is-ai-agent for this calls it
  instead (ADR-0267).

## [0.6.9](https://github.com/crumbkit/crumbkit/compare/v0.6.8...v0.6.9) - 2026-12-14
### Fixed

- crumbkit: after `Refused::withhold_typed`, a flag given no value is
  refused with "`--slug` needs a value", or "an argument needs a value" for a
  hidden flag, in place of "the value of `--slug` is not one that it takes".

## [0.6.8](https://github.com/crumbkit/crumbkit/compare/v0.6.7...v0.6.8) - 2026-12-13
### Added

- crumbkit: `Refused::withhold_typed` prints a refused command line without
  the words that the caller typed, naming only the flags, arguments and
  subcommands that the command declares and shows (ADR-0266).

## [0.6.7](https://github.com/crumbkit/crumbkit/compare/v0.6.6...v0.6.7) - 2026-12-09
### Fixed

- crumbkit-usage: the `--exclude-program` help, the program-name rule and the
  usage schemas give a test runner as their example, so an adopting tool's
  generated docs and goldens name no other tool.

## [0.6.6](https://github.com/crumbkit/crumbkit/compare/v0.6.5...v0.6.6) - 2026-12-06
### Fixed

- cargo-crumbkit: every command declares its effects: `weigh` and
  `tool-skill check` build and run the binary that `--bin` names, `docs` and
  `tool-skill draft` also replace the file they write, and `commands list`
  only reads.
- crumbkit: in a tool with a Help root, the built-in `schemas show` and
  `commands list` refusals recover under that root, such as `cargo crumbkit
  schemas list`, and `schemas show` names the tool as `cargo crumbkit`.
- crumbkit: in a tool with a Help root, the `Next:` step of `schemas list`
  and the recovery of a `schemas show` cut by the output budget run under
  that root, such as `cargo crumbkit schemas show <ID>...`.

## [0.6.5](https://github.com/crumbkit/crumbkit/compare/v0.6.4...v0.6.5) - 2026-12-05
### Added

- cargo-crumbkit: `cargo crumbkit schemas list` lists the JSON documents that
  cargo crumbkit prints, and `schemas show` prints each one's JSON Schema, so
  a tool browser such as flightdeck can load cargo crumbkit.
- crumbkit: the repository publishes the rules each crate brings as
  profiles under `profiles/`, with clippy fragments under
  `baseline/clippy/`, which a repository adopts with a
  `crumbkit-standards.toml` map ([standards/adoption]).

## [0.6.4](https://github.com/crumbkit/crumbkit/compare/v0.6.3...v0.6.4) - 2026-12-03
### Added

- crumbkit-client: a new crate that reads another crumbkit tool's `--json`
  documents and failure document into typed results, and tells an absent
  field from a null one ([behaviour/reading]).
- crumbkit-test: the off-by-default `contracts` feature adds
  `check_reader_fixture`, which checks a reader's fixture against a pinned
  producer schema and probes it with absent, zero and null fields, and
  `check_vectors` ([behaviour/reading]).

## [0.6.3](https://github.com/crumbkit/crumbkit/compare/v0.6.2...v0.6.3) - 2026-12-02
### Added

- cargo-crumbkit: the skill's "Suggest guides from usage" job turns one tool's
  `self usage` findings into guide text and tool changes. It always prints a
  `cargo-crumbkit/guide-report/v1` report, and can also write Board tasks or
  entries in the caller's named place ([behaviour/help/skill-guides]).
- cargo-crumbkit: the crate checks in its command reference at
  `crates/cargo-crumbkit/docs/commands.md`, and a test fails when the reference
  no longer matches the help of the built binary.
- crumbkit: `Quoted` and `QuotedPath` print untrusted text or a path in a
  message only when it is name-shaped, and `(not quoted)` otherwise. Their
  JSON form is the text or `null` ([behaviour/failures]).

### Fixed

- crumbkit-derive: a bare field name in `code`, such as a tuple variant's
  `f0`, returns the field's code when the field's type is `Code<'_>`, where
  it failed to compile ([behaviour/failures/derive]).
- crumbkit-test: when the kill of a run that passed its timeout returns an
  error, the check still reaps the run if it has exited, so the run does not
  stay a zombie process ([behaviour/checks/end-to-end]).

## [0.6.2](https://github.com/crumbkit/crumbkit/compare/v0.6.1...v0.6.2) - 2026-11-19
### Added

- crumbkit: `Topic::guide` declares a task guide that `help` prints as numbered steps, and
  `check_help` parses each command of it. `Topic::text` returns "" for a guide, so read a
  topic with `Topic::render` ([behaviour/help/guides]).
- crumbkit: `Step::see(about, tool, topic)` declares a guide step that another tool's topic
  carries out; `help` prints `$ <tool> help <topic>`, and `check_help` checks both names
  ([behaviour/help/guides]).

## [0.6.1](https://github.com/crumbkit/crumbkit/compare/v0.6.0...v0.6.1) - 2026-11-17

### Fixed

- crumbkit: the `runs_program` schema description and the effects page say it is
  true only for a command that is open-world and not read-only
  ([behaviour/effects]).
- crumbkit-usage: `self runs export` skips a usage log line that names a
  command, flag or code the tool could not have written, as `self usage`
  does ([behaviour/usage-log/export]).
- crumbkit: `interrupt::install` returns `InstallError::Taken` when another
  handler, such as the signal thread of `crumbkit_usage::start`, already ends
  the process on SIGINT. Use `start_under(crumbkit::interrupt::clean_up)`
  ([behaviour/interrupts]).
- crumbkit-usage: `start` starts no signal thread when the interrupt owner is
  installed, so the first Ctrl-C inside a window no longer ends the tool
  ([behaviour/interrupts]).
- crumbkit: open `interrupt` windows share one request, and the window closes
  when its last guard drops, so a Ctrl-C is no longer lost when one guard
  drops ([behaviour/interrupts]).
- crumbkit-durable: on Unix, `PathLock::acquire` refuses a lock file that another
  user owns, even for root, with `PermissionDenied`. Acquires fail on mounts
  that report a fixed owner, such as NFS `all_squash`; use a local file system
  ([behaviour/durable-files]).
- crumbkit-aliases: a `Source::table` entry with no words no longer expands to
  nothing. `aliases list` shows it with a problem, as for a file entry, and the
  root help leaves it out ([behaviour/parsing/aliases]).
- crumbkit-process: a run whose wait for the child fails with `ECHILD` no
  longer sends SIGKILL to the child's process group on unwind or drop, because
  the id may name another group by then ([behaviour/processes]).

## [0.6.0](https://github.com/crumbkit/crumbkit/compare/v0.5.0...v0.6.0) - 2026-11-17

### Added

- crumbkit: `Code::from_spelling` is a `const fn` that builds a code from its
  full spelling, such as `"shelf::books::not_found"`, and `Code::as_str`
  returns that spelling as a `&'static str` for a declared code
  ([behaviour/failures]).
- crumbkit: `ToolName::code_component` names the component that a code prints
  with ([behaviour/failures]).
- crumbkit-derive: `#[derive(Failure)]` takes `code = EXPR` with `codes = [..]`
  naming the codes it returns. A foreign error is forwarded through a newtype
  that implements `Failure` ([behaviour/failures/derive]).
- crumbkit: `Recovery::after` puts a repair before a `Then::Retry`,
  `Then::Run` or `Then::Terminal`. It prints the repair then the step, and
  JSON gives it the step kind `after` with `repair` and `then`
  ([behaviour/failures/recoveries]).
- crumbkit: `Recovery::program` names another program's command. It prints
  ``run `git status` `` and, in JSON, a step of kind `program`.
  `check_recoveries` reports it and ends the branch
  ([behaviour/failures/recoveries]).
- crumbkit: `Leaf::notes` sets notes that a leaf's `-h` and `--help` print
  under `Notes:` right after its examples. A tool that wrote a `Notes:`
  section in `after_help` moves it there
  ([behaviour/help/leaves]).
- crumbkit-test: `check_help` fails a leaf note that is empty or holds a line
  break ([behaviour/help/leaves]).
- crumbkit: `Lazy<S>` is the field type of a command group that builds its
  arguments only when the caller types the group's word, and `reach`
  expands the lazy groups that typed words pass through
  ([behaviour/help/built-in]).
- crumbkit-derive: `#[derive(Row)]` takes `children`, `whole`, `problem_by`,
  `warning_by`, `flatten` and `remote = TYPE`, which write `CHILDREN`,
  `WHOLE`, `Problem::by`, `Warning::by`, a flattened field's columns and an
  impl from a mirror struct ([behaviour/output/listings]).
- crumbkit: the hidden `__row_columns` function joins the column lists that
  the derive builds for a flattened field.

- crumbkit-process: `RunOptions::overdue` calls a report once when a time
  passes while the child still runs, and the run goes on waiting without
  signalling the child. `ChildFinished::was_overdue` says whether it ran
  ([behaviour/process-runs]).
- crumbkit: `Failure::causes` returns the reasons a failure lists side by
  side. Text prints a `cause:` line for each after the `source()` chain's, and
  the failure document gains an optional array `causes`. crumbkit-derive:
  `causes = EXPR` ([behaviour/failures]).

- crumbkit-test: `Unprovoked::area` lists every declared code of one area
  under one reason for `check_recoveries` and `check_twins`, and the recovery
  report names each code it excuses.
- crumbkit: the `interrupt` feature adds `interrupt::install`. The first
  Ctrl-C inside a window makes `Interrupt::check` return `Interrupted`
  (exit 130) and the process keeps running. A second Ctrl-C runs the
  `interrupt::clean_up` functions and ends it
  ([behaviour/interrupts]).
- crumbkit: `RowReports::reports_problem` asks a row whether it reports a
  problem, as `Row::PROBLEM` decides. Every `Row` has it through a blanket
  impl, so a row type cannot override the answer
  ([behaviour/output/listings]).
- crumbkit: `Row::WARNING` and `Warning` mark a row that deserves attention
  and leaves the exit code at 0, and a note counts such rows.
  `RowReports::reports_warning` asks one row
  ([behaviour/output/listings]).
- crumbkit-derive: `#[row(warning)]` on a column field writes `Warning::field`
  ([behaviour/output/listings]).
- crumbkit-test: `check_help` fails a warning column that is not one of
  `COLUMNS`, a `Warning::field` field with no empty value, and a warning field
  that is also the problem field ([behaviour/help/checks]).

- crumbkit: each argument of a `commands list` row has `after_double_dash`,
  which is `true` for an argument that takes the values written after `--`
  (clap's `last` setting) and `false` for every other argument
  ([behaviour/help/commands-list]).

- crumbkit: `Effects::runs_program` marks a command that runs a program the
  caller names and also sets open-world. Help words it, and the `effects`
  object of a `commands list` row has `runs_program`
  ([behaviour/effects]).

- crumbkit: `Help::aliases` takes a function of the clap root and a `Scope`,
  and `Help::alias_scope` chooses `Shipped` (the default) or `All`. The root's
  help line reads `Aliases:` ([behaviour/parsing/aliases]).

- crumbkit: `Failure::sentence` returns a fixed sentence that a person
  reviewed, and `Error::sentence` returns the one of the failure inside. The
  failure document gains an optional string `sentence`
  ([behaviour/failures]).

- crumbkit-derive: `#[derive(Failure)]` accepts `sentence = "..."`, which is
  one line with no `{`, and `#[failure(reviewed)]` on the type makes a
  variant without one a compile error that names the variant
  ([behaviour/failures/derive]).

- crumbkit-durable: a new crate whose `write_atomically` replaces a file
  through a new temporary file, a sync, a rename and a directory sync, so a
  reader or a crash sees the old bytes or the new bytes
  ([behaviour/durable-files]).
- crumbkit-usage: the usage record gains optional `lock_ms` and `context`
  fields, set with `lock_waited` and `context`. `self usage` counts lock waits
  as waiting, and `self runs list` and `self figures list` take `--context`
  ([behaviour/usage-log]).
- crumbkit-durable: `PathLock::acquire` locks a lock file and checks that
  the locked file is still at the path, so a holder that waited while
  another program replaced the file locks the new one
  ([behaviour/durable-files]).
- crumbkit-durable: `PathLock::waited` returns how long the acquire that made
  the lock took ([behaviour/durable-files]).
- crumbkit-aliases: `Aliases` holds ordered `Source`s, a file, a table or a
  lazy loader, and the first source with a match wins. A key can be several
  words, such as `wt ls` ([behaviour/parsing/aliases]).
- crumbkit-aliases: `aliases list` names each row's source in `from` and shows
  one problem row for a source that cannot be read
  ([behaviour/parsing/aliases]).
- crumbkit-aliases: `Aliases::shipped_names` and `Source::unlisted` choose the
  aliases that help names ([behaviour/parsing/aliases]).

### Changed

- crumbkit: breaking: `Code::runtime` takes one spelled text in place of three
  segments, and returns `RuntimeCodeError::Parts` for text that does not split
  into three. `CodeBuf` holds one text ([behaviour/failures]).
- crumbkit: breaking: the failure document's steps gain the kind `after`, and
  its id stays `failure/v1`. Every schema that embeds the failure schema
  gains the member ([behaviour/failures/recoveries]).
- crumbkit: `Recovery::Retry` promises that the next run starts clean
  ([behaviour/failures/recoveries]).
- crumbkit: breaking: the failure document's steps gain the kind `program`,
  and its id stays `failure/v1`. Every schema that embeds the failure schema
  gains the member ([behaviour/failures/recoveries]).
- crumbkit-aliases: breaking: `Aliases::expand` takes `&mut Command`, so it
  expands a lazy group that the typed words name
  ([behaviour/parsing/aliases]).
- crumbkit-test: the checks walk a clone of a tree that holds a lazy group
  with each group expanded ([behaviour/help/built-in]).
- Lower benchmark limits, because the built-in groups of shelf are lazy
  ([behaviour/help/built-in]).
- crumbkit: OUTPUT-3 lists rows that report a problem first, then rows that
  report a warning, then the rest. `Document::only_problems` also lists the
  rows that report a warning, and its `Rows:` help line says so
  ([behaviour/output/listings]).
- crumbkit-usage: the docs of `start_under` name `interrupt::clean_up`
  ([behaviour/interrupts]).
- crumbkit-test: breaking: `Recoveries::new` and `Twins::new` take one code
  list, such as `CODES` or `&codes` of a `Vec`. `Recoveries::lists` and
  `Twins::lists` take one list for each error type. The twin check reports a
  code that two lists share once ([behaviour/failures]).
- crumbkit-skills: `skills_command!` takes the tool's name and defines the
  `skills` enum, so the `skills` help names the tool. It removes
  `SkillsCommand`. `install_leaf`, `check_leaf` and `print_leaf` become the
  enum's functions, and `run` and `run_to` take `impl Into<SkillsAction>`
  ([crumbkit-skills]).
- crumbkit: a command line that names a group without its subcommand
  prints the group's `-h` page on standard output and exits 0, as a help
  run. The bare root and a group followed by `--` stay refusals ([behaviour/failures]).
- crumbkit, crumbkit-skills, crumbkit-usage, cargo-crumbkit: installs, the
  usage trim, `docs` and `tool-skill draft` write through crumbkit-durable.
  `docs` and `draft` replace a symbolic link at the output path, and the
  file gets mode `0666` less the umask ([behaviour/durable-files]).
- crumbkit, crumbkit-usage: jiff replaces humantime (RUSTSEC-2026-0542).
  `self usage --since` reads jiff's friendly durations: `1y` and `3mo` count
  calendar years and months, and a capital `M`, `0`, `1.5d` and `-1h` no
  longer parse ([behaviour/usage-log/report]).

### Removed

- crumbkit: breaking: `Code::new` is removed. A tool calls
  `Code::from_spelling("shelf::books::not_found")` ([behaviour/failures]).
- crumbkit: breaking: `Spelling::split` is removed. A tool calls
  `Code::runtime(text)` ([behaviour/failures]).
- crumbkit: breaking: `ToolName::code` is removed. A tool calls
  `ToolName::code_component` ([behaviour/failures]).
- crumbkit: breaking: `Help::personal_aliases`, `without_personal_aliases` and
  `get_personal_aliases` are removed. A tool calls `Help::aliases` and
  `Help::alias_scope` ([behaviour/parsing/aliases]).
- crumbkit: breaking: `files::write_atomically` is removed. A caller uses
  `crumbkit_durable::write_atomically(path, text.as_bytes(), Mode::Umask)`
  ([behaviour/durable-files]).
- crumbkit-aliases: breaking: the functions `expand`, `names` and `list` are
  methods of `Aliases`, and `list` returns the `Listing` without a `Result`.
  `file` stays and its path goes to `Source::file`
  ([behaviour/parsing/aliases]).
- crumbkit-aliases: breaking: the `codes` module and the code
  `<tool>::aliases::unreadable` are removed, because a source that cannot be
  read is one problem row of `aliases list` ([behaviour/parsing/aliases]).
- crumbkit-test: `check_help` fails a headed leaf whose row type has a
  `Bytes` field that is not marked `#[serde(flatten)]` and names the field,
  and passes a headed row type whose schema has no properties
  ([behaviour/help/examples]).

### Fixed

- crumbkit: a headed leaf's help and `commands list` row name `text` and
  `base64` only when its row type has them, and `--fields` on a row type with
  no named fields is refused with the hint `drop --fields`
  ([behaviour/help/examples]).
- crumbkit-usage: usage logging now works on file systems without hard
  links, such as FAT, and two runs that find a damaged key at once end with
  the same key, because a run writes the key under the log's lock
  ([behaviour/usage-log]).
- crumbkit-test: `SNAPSHOTS=overwrite` is safe with parallel test processes.
  Each golden file is written through a temporary file and a rename, and a
  run that skips an example keeps its golden files
  ([behaviour/checks/golden-files]).

## [0.5.0](https://github.com/crumbkit/crumbkit/compare/v0.4.1...v0.5.0) - 2026-11-14
### Added

- crumbkit: `CodeBuf` is a failure code that owns its three segments.
  `Code::to_buf` makes one and `CodeBuf::as_code` lends the code back. A
  failure that learns its code at run time stores a `CodeBuf`
  ([behaviour/failures]).
- crumbkit: `Total` is a listing's total: `Exact` for a counted listing,
  `AtLeast` for a capped one and `Unknown` for an uncounted one, which says
  whether its source holds more rows ([behaviour/output/listings]).
- crumbkit-derive: `#[derive(Row)]` writes a struct's `Row` impl from
  `#[row(column)]`, `#[row(long)]`, `#[row(uncut)]` and `#[row(problem)]` on
  its fields, with each name as serde serializes it. crumbkit's `derive`
  feature re-exports it ([behaviour/adoption]).
- crumbkit: `Problem` says which rows of a row type report a problem.
  `Problem::field` names a field whose value marks a problem, and
  `Problem::by` takes a function that decides and names the column that
  shows the state ([behaviour/output/listings]).
- crumbkit: `Line` holds the form of a row's own text line for help and the
  function that builds each row's line ([behaviour/output/shapes]).
- crumbkit-skills: `SkillsCommand`, `run` and `run_to` mount a tool's
  `skills` commands, and `install_leaf`, `check_leaf` and `print_leaf`
  return their leaves for the path the tool gives, so a tool no longer
  copies the dispatch ([crumbkit-skills]).
- crumbkit: `declare_completion_variable` declares the tool's completion
  variable without answering a request, so a tool with its own completion
  handler gets a registration that sets its variable
  ([behaviour/parsing/completion]).
- crumbkit: `CommandsList::path` returns the words of `PATH`
  ([behaviour/help/commands-list]).
- crumbkit: `Call::flag` names a flag that takes no value as set, such as
  `--password-auth`, so a `Recovery::Terminal` call can include it.
  Rendering a call refuses `flag` on an argument that takes a value with
  `CallError::TakesAValue` ([behaviour/failures]).

### Changed

- crumbkit-process: breaking: `Capture` has private fields. A caller writes
  `Capture::discard()`, `inherit()`, `tail(limit)`, `whole(limit)` or
  `lines(queue, total)`, and sets the other limits on `WholeCapture` and
  `LineCapture` with builder methods ([behaviour/processes]).
- crumbkit: breaking: `Picker` requires `Sync`, so `Tool` is `Send` and
  `Sync` and can be a `static` that threads share. A picker with a `Cell`
  or `RefCell` keeps its state in a `Mutex` or an atomic
  ([behaviour/effects/pickers]).
- crumbkit: breaking: `Code` is `Code<'a>` and borrows its segments. A
  declared constant is written `Code<'static>`, as in
  `const NOT_FOUND: Code<'static> = Code::new(..)` ([behaviour/failures]).
- crumbkit: breaking: `Code::runtime` returns a `Code<'a>` that borrows the
  text it was given and keeps no copy, so a process makes any number of
  run-time codes ([behaviour/failures]).
- crumbkit: breaking: `Failure::code` returns `Code<'_>` by value. A
  hand-written impl changes `fn code(&self) -> &'static Code { &X }` to
  `fn code(&self) -> Code<'_> { X }`, and `#[derive(Failure)]` emits the new
  signature ([behaviour/failures]).
- crumbkit: breaking: `Tool::failure_exit`, `Run::failure_exit`,
  `Run::listed_exit`, `events::tolerated` and `Observer::tolerated` take a
  `Code<'_>` by value. A caller drops the `&` before the code. An observer
  that keeps a tolerated code stores `code.to_buf()`
  ([behaviour/failures/exit-codes]).
- crumbkit: breaking: `Observer::failed`, `Spelling::spell` and
  `ToolName::code` take a `Code<'_>` by value. A caller writes
  `spelling.spell(failure.code())` without the `&`, and an observer that
  keeps the code stores `code.to_buf()` ([behaviour/failures]).
- crumbkit: breaking: `Refused::code` is a `const fn` and returns
  `Code<'static>` by value, where it returned `&'static Code`. A caller drops
  the `*` or `&` it used on the result ([behaviour/failures]).
- crumbkit: breaking: the view flags have the clap ids `crumbkit_json`,
  `crumbkit_fields`, `crumbkit_long` and `crumbkit_full`. A tool that
  declares them by hand, or names one in `Call::arg`, uses
  `ViewFlags::JSON_ID` and the other constants ([behaviour/output]).
- crumbkit: breaking: `Refused::flags` and `Refused::value` report a typed
  view flag by its new id, such as `crumbkit_json` for `--json`
  ([behaviour/parsing]).
- crumbkit: breaking: a tool's own argument with the long name `--json`,
  `--fields`, `--long` or `--full` on a command that the global view flags
  reach now fails clap's debug asserts. The tool gives it another long name
  ([behaviour/parsing]).
- crumbkit: breaking: `events::observe` returns `Observing`, which says
  whether it installed the observer, installed it late, or refused it as
  full or completing. A caller that used the `bool` calls `.installed()`
  ([behaviour/run-observer]).
- crumbkit: breaking: `Listing::total` returns `Total`: an exact count, a
  lower bound or no count. A caller that used the `Option<usize>` calls
  `Total::exact`. `Listing::capped(false)` no longer undoes an earlier
  `capped(true)` ([behaviour/output/listings]).
- crumbkit: breaking: `Row::PROBLEM` is an `Option<Problem<Self>>`. A row
  type changes `Some("status")` to `Some(Problem::field("status"))`
  ([behaviour/output/listings]).
- crumbkit-test: breaking: `check_help` fails a `Problem::by` whose column
  is not one of the row type's `COLUMNS`, as it fails such a
  `Problem::field` ([behaviour/output/listings]).
- crumbkit: breaking: `Row::LINE` is an `Option<Line<Self>>`. A row type
  changes `Some("<NAME>: <ABOUT>")` to
  `Some(Line::new("<NAME>: <ABOUT>", Self::line))`, where `line` is the body
  of its `text_line`. A row type that set `LINE` without `text_line` passes
  `|_| None` ([behaviour/output/shapes]).
- crumbkit: breaking: `Row::CHILDREN` is an `Option<Children<Self>>`. A row
  type passes the body of its `child_lines` to `Children::lines`, as in
  `.lines(Self::parts)` or `.lines(|row: &Self| ..)`, and that of
  `long_child_lines` to `Children::long_lines`. `LeafDocument::children`
  returns `Option<Children<()>>` ([behaviour/output/shapes]).
- crumbkit-test: `Failing::new`, `RuntimeFailing::new`,
  `RuntimeFailing::line` and `Unprovoked::new` take codes of any lifetime, so
  they also accept codes from `Code::runtime` that borrow the test's own text
  ([behaviour/failures]).
- crumbkit-test: `Recoveries::new` and `Twins::new` take codes of any
  lifetime, so they also accept codes from `Code::runtime` that borrow the
  test's own text ([behaviour/failures]).
- crumbkit: breaking: `Exit::failures`, `Exit::get_failures`, a derived
  `CODES` list and the `codes::ALL` lists of crumbkit, crumbkit-child and
  crumbkit-aliases hold codes by value, as `&'static [Code<'static>]`. A
  tool writes `.failures(&[LOCKED])` for `.failures(&[&LOCKED])`
  ([behaviour/failures/exit-codes]).
- crumbkit-test: breaking: `Failing::new` and `Unprovoked::new` take a
  `Code<'a>` by value, and `Recoveries::new` and `Twins::new` take lists
  of codes by value. A test writes `Failing::new(NOT_FOUND, ..)` for
  `Failing::new(&NOT_FOUND, ..)` ([behaviour/failures]).
- crumbkit: breaking: `complete_to` takes the completion variable before the
  function that builds the command, as `complete_with` does. A caller swaps
  its second and third arguments ([behaviour/parsing/completion]).
- crumbkit: a listing cut short by the output budget names `--limit` in its
  line only when its command has `--limit`, and names only `--fields`
  otherwise ([behaviour/output/budget]).
- crumbkit-test: the opt-out report's `root-verbs` declaration says that
  root help lists a verb under the heading of the root goal that names it,
  when one does, in place of always naming `Verbs`
  ([behaviour/adoption/declarations]).
- crumbkit: `commands list` refuses a `PATH` word that names no visible
  command with a message that names only the visible commands before it,
  and never repeats the typed word ([behaviour/help/commands-list]).

### Removed

- crumbkit: breaking: `RuntimeCodeError::Full` and the limit of 256 run-time
  codes for each process are removed. A match on `RuntimeCodeError` drops the
  `Full` arm ([behaviour/failures]).
- crumbkit: breaking: `Listing::next` is removed. A caller changes
  `.next(call, "phrase.")` to `.step(Step::new("Sentence.").call(call))`,
  and the step prints on two lines: `Next: Sentence.`, then the command.
  It prints where it is called, so a call moved to the front prints first
  ([behaviour/output/listings]).
- crumbkit: breaking: `Row::is_problem` is removed. A row type that
  overrode it sets `PROBLEM` to `Some(Problem::by("state", Self::failed))`,
  with the method's body in `failed` and the column that shows the state. A
  caller that asked a row writes
  `R::PROBLEM.is_some_and(|problem| problem.reports(row))`
  ([behaviour/output/listings]).
- crumbkit: breaking: `Row::text_line` is removed, and `Row::LINE` holds the
  function. A caller that asked a row for its line writes
  `R::LINE.and_then(|line| line.text(row))` ([behaviour/output/shapes]).
- crumbkit: breaking: `Row::child_lines` and `Row::long_child_lines` are
  removed, and `Row::CHILDREN` holds the functions. A caller that asked a row
  for its lines writes `R::CHILDREN.map(|children| children.lines_for(row))`.
  `Children` has no `PartialEq` ([behaviour/output/shapes]).
- crumbkit-test: breaking: `Unprovoked::from_code`,
  `Recoveries::from_codes` and `Twins::from_codes` are removed. A test with
  run-time codes writes `let lists = [codes.as_slice()];` and passes
  `&lists` to `Recoveries::new` or `Twins::new` ([behaviour/failures]).

## [0.4.1](https://github.com/crumbkit/crumbkit/compare/v0.4.0...v0.4.1) - 2026-11-12### Added

- crumbkit: the module `queries` holds the command lines that a program
  which reads a tool runs, such as `commands list --json --full --all
  --no-input`, as `Query` constants and the list `QUERIES`
  ([behaviour/schemas/commands]).
- cargo-crumbkit: every command takes `--no-input`
  ([behaviour/schemas/commands]).

### Changed

- crumbkit-test: `check_mounts` fails when a command the tool mounts
  refuses a query of `crumbkit::queries`, and names the type that adds
  each missing flag: `NoInput`, `ViewFlags` or `Page`
  ([behaviour/schemas/commands]).

## [0.4.0](https://github.com/crumbkit/crumbkit/compare/v0.3.2...v0.4.0) - 2026-11-11
### Added

- crumbkit-skills: `Skill::files` names the files that a skill reads beside
  its `SKILL.md`. `skills install` writes them before `SKILL.md`, `skills
  check` reports one that is missing or differs, and `skills print` names
  them ([crumbkit-skills]).
- crumbkit-skills: a tool ships several agent skills. `skills install`
  writes each skill into a folder named after the skill, and `skills
  check` reports each one ([crumbkit-skills]).
- cargo-crumbkit: `cargo crumbkit skills install`, `check` and `print`
  install its own agent skill, which says what each command is for and
  audits a tool for places that should use crumbkit, writing a JSON report
  ([cargo-crumbkit]).
- cargo-crumbkit: `weigh`, `docs` and `tool-skill check` run a binary named
  `cargo-<name>` with `<name>` as its first word, as cargo does, so they
  read a cargo subcommand's commands ([behaviour/help/skill-check]).

### Changed

- crumbkit-skills: `install` and `check` take `&[Skill]`, and their rows
  and `SkillText` gain `skill`. `Skill::new` reads the skill's name from
  the `name:` line of its frontmatter, and `Skill::tool` returns the
  tool's name ([crumbkit-skills]).
- crumbkit-skills: the frontmatter `name:` names a skill's folder, and a
  text without one no longer compiles. When it differs from the tool's
  name, the old `<dir>/<tool>` folder stays, and agents load both
  copies until the person removes it ([crumbkit-skills]).
- cargo-crumbkit: `cargo crumbkit skill draft` and `skill check` are now
  `tool-skill draft` and `tool-skill check`, and their documents are
  `crumbkit/tool-skill-draft/v1` and `crumbkit/tool-skill-check/v1`. The
  old names have no alias ([behaviour/help/skill-check]).
- cargo-crumbkit: `tool-skill check` reads every Markdown file under the
  tool's `skill` folder, subfolders included, and `--skill` takes a file or a
  folder. The summary's `file` names the path checked
  ([behaviour/help/skill-check]).

## [0.3.2](https://github.com/crumbkit/crumbkit/compare/v0.3.1...v0.3.2) - 2026-11-10
### Added

- crumbkit-usage: a program marks the runs it starts with `<TOOL>_PROGRAM`,
  such as `SHELF_PROGRAM=flightdeck`, and the log records it under `program`.
  An invalid value prints a warning on standard error
  ([behaviour/usage-log/program]).
- crumbkit-usage: `self usage`, `self figures list` and `self runs list`
  take `--exclude-program <NAME>`, which leaves out the runs that the named
  program marked before anything is counted ([behaviour/usage-log/program]).
- crumbkit: every `commands list` row has `built_in`, which is `true` for a
  command that crumbkit or one of its add-on crates provides and for a group
  whose visible commands are all such commands
  ([behaviour/help/built-in]).

### Fixed

- crumbkit-test: the example check redacts a Windows temporary path in the
  form that a tool prints, without the `\\?\` prefix, as well as in the
  verbatim form, so `[XDG_CONFIG_HOME]` and `[ROOT]` replace it
  ([behaviour/checks]).
- crumbkit-test: the example check writes the rest of a path under a
  redacted directory with `/` separators, so a golden written on Unix, such
  as `[XDG_CONFIG_HOME]/fish/completions/shelf.fish`, matches the output of
  a run on Windows ([behaviour/checks]).

## [0.3.1](https://github.com/crumbkit/crumbkit/compare/v0.3.0...v0.3.1) - 2026-11-10
### Added

- crumbkit: the `complete` feature adds `completion install`, `check` and
  `print`, which write the registration where fish, bash or zsh loads it,
  report a stale file and print the script. crumbkit-skills shares the new
  `crumbkit::files` ([behaviour/parsing/completion]).
- cargo-crumbkit: `cargo crumbkit skill draft --bin <NAME>` rewrites the
  generated sections of a tool's SKILL.md, including the most-used commands
  from exported usage, and `--check` exits with 1 when a draft would change
  them ([cargo-crumbkit], [behaviour/help/skill-draft]).
- crumbkit-skills: the new crate gives a tool `skills install`, `skills check`
  and `skills print`, which install its embedded agent skill and check the
  installed copies ([crumbkit-skills]).
- cargo-crumbkit: `cargo crumbkit skill check --bin <NAME>` checks each
  command line in a tool's SKILL.md against its commands, flags and values,
  and exits with 1 when one fails ([cargo-crumbkit],
  [behaviour/help/skill-check]).
- crumbkit-usage: `self runs export` prints the stored usage records after
  the run that `--after` names, with their keyed hashes, and marks a
  possible gap after a trim. shelf mounts it ([behaviour/usage-log/export]).

## [0.3.0] - 2026-11-10

### Added

- crumbkit: `Recovery::Terminal` says a person must run a command in a
  terminal. Text prints a `help:` line naming the command and the terminal,
  and JSON prints `{"kind":"terminal","call":"..."}` ([behaviour/failures]).
- crumbkit: each argument of a `commands list` row has `value_hint`, the
  kebab-case name of clap's `ValueHint`, which is `any-path` for a `PathBuf`
  argument and `null` when clap reports none
  ([behaviour/help/commands-list]).
- crumbkit-process: `RunOptions::around_spawn` runs a hook around the start
  of a run's child, which can fail after the start and have the child stopped
  ([behaviour/processes]).
- crumbkit-process: [`Cancel`] states that any thread may cancel at any time,
  how the run reports it, and how a tool bridges a polled flag to it
  ([behaviour/processes]).
- crumbkit-process: `RunOptions::stdout_copy` and `stderr_copy` give a function
  each chunk of a stream while the capture keeps its limit
  ([behaviour/processes]).
- crumbkit-process: `Capture::Inherit` sends a stream to the tool's own, so a
  run can hold an interactive step and return ([behaviour/processes]).
- crumbkit-process: `RunOptions::report_survivors` and
  `ChildFinished::survivors` say whether a process in the child's group outlived
  it ([behaviour/processes]).
- crumbkit-process: `REAP_GRACE` bounds how long a run on Unix waits for its
  child's group to be empty ([behaviour/processes]).
- crumbkit-usage: `self runs list`, mounted with `SelfRuns`, `runs` and
  `SELF_RUNS_LIST`, prints each run in the usage log grouped by session, as
  the `<tool>/self-runs-list/v1` document ([behaviour/usage-log/report]).
- crumbkit-usage: the figures of `self figures list` and of
  `self usage --json --full` give each command `p50_ms`, `p50_out_bytes`
  and `cut_short`, the runs whose output a listing or stream cut short
  ([behaviour/usage-log/report]).

### Changed

- crumbkit-usage: `self usage`, `self figures list` and `self runs list`
  skip and count a record whose trace id is not 32 lowercase hex digits or
  whose span ids are not 16 ([behaviour/usage-log/report]).
- crumbkit-process: on Unix a run returns once its child's group is empty,
  for at most `REAP_GRACE` after the child exits, and on macOS kills the
  group again while a live process is left ([behaviour/processes]).
- crumbkit-process: breaking: `Capture::Lines` has the fields `long` and
  `end`, so a run can skip a line over its limit with `LongLine::Skip` and
  split on a byte other than a newline ([behaviour/processes]).
- crumbkit-process: breaking: `Input` has the variant `File`, which gives the
  child a file or the read end of a pipe, and no longer implements
  `PartialEq` ([behaviour/processes]).
- crumbkit-process: breaking: `Input::Bytes` holds a `Zeroizing<Vec<u8>>`, so
  the bytes are cleared when the settings drop and `Debug` prints only their
  length ([behaviour/processes]).

## [0.2.0] - 2026-11-09

### Added

- crumbkit-test: [`Suite`] holds the inputs of every convention check, and
  `crumbkit_test::conventions!` expands it to one named test for each check. A
  check whose input is missing fails and names the input, unless `Suite::skip`
  gives a reason ([behaviour/checks]).
- crumbkit: `Run::fail` prints a failure, reports its exit code and returns
  it, for a command that ends without `finish` ([behaviour/output/shapes]).
- crumbkit: `Recovery::none` and `Recovery::hint` build a recovery from text,
  and `#[failure(no_next_step = "...")]` declares a failure with no next step
  ([behaviour/failures]).
- crumbkit: `Run::no_input` reports whether the caller passed `--no-input`.
- crumbkit-process: [`run`] runs a child in a process group or job object
  of its own, reads its output within byte limits and a deadline, stops it
  with an [`Escalation`], and reaps it ([behaviour/processes]).
- crumbkit-process: a child that moved to another process group still gets
  each signal, and on macOS the wait for a stopped child does not poll
  ([behaviour/processes]).
- crumbkit-process: a stream can arrive line by line through a bounded
  queue from [`line_queue`] while the child runs ([behaviour/processes]).
- crumbkit-process: `ChildFinished::status` gives the child's own status even
  when the run stopped it, and `Status::shell_code` gives it as a shell
  would, such as 130 for a child that SIGINT ended ([behaviour/processes]).
- crumbkit-process: `forward::handed_over` tells the forwarder that a child
  is about to take the terminal, so Ctrl-C ends only that child
  ([behaviour/processes]).
- crumbkit-process: the off-by-default `forward` feature stops every live
  child group when the tool receives SIGINT, SIGTERM or SIGHUP, and then
  ends the tool as the signal would have ([behaviour/processes]).
- crumbkit-usage: [`start_under`] starts the log with no signal thread and
  hands the tool the function that writes the interrupted line, so a tool
  with crumbkit-process's `forward` feature has one owner of each signal
  ([behaviour/usage-log]).
- crumbkit: the `commands list` row of a leaf that prints no result has
  `prints_no_result: true`, which tells it from a leaf without a document
  ([behaviour/help/commands-list]).

### Changed

- crumbkit: breaking: `Rename`, `Failures::codes`, `Leaf::codes` and
  `Tool::printed` are removed, so a tool's failures print crumbkit's own code.
  `Tool::failure_exit` takes only the code ([behaviour/failures]).
- crumbkit: breaking: `Spelling::custom` and `Failures::spelling` are removed,
  so every code prints in `Spelling::COLONS` ([behaviour/failures]).
- crumbkit: breaking: `Tool::dashed_forms`, `Tool::get_dashed_forms`,
  `dashed_form`, `dashed_name` and `is_dashed` are removed, so a command answers
  only to its own names ([behaviour/parsing]).
- crumbkit: breaking: `complete`, `complete_with`, `complete_with_words`,
  `complete_to` and `command_path` no longer take the tool record
  ([behaviour/parsing]).
- crumbkit-test: breaking: `check_codes` is removed, because every code that
  `Code::new` accepts passes its rules ([behaviour/checks]).
- crumbkit-test: breaking: the opt-outs report no longer lists code renames, a
  code spelling or dashed forms ([behaviour/adoption/declarations]).
- crumbkit-usage: breaking: the usage report leaves out and counts a log line
  whose code holds `.` or `/`, because every code now prints with `::`
  ([behaviour/usage-log]).
- crumbkit-process: breaking: `Outcome::Code` and `Outcome::Signal` are
  `Outcome::Ended(Status)`, and `Stop` is `StopReason`
  ([behaviour/processes]).
- crumbkit: breaking: `form::ReadFailure` moved to `crumbkit_test`, and
  `RecoveryStep` is read from `crumbkit_test` too. The `form` module is gone.
- crumbkit: breaking: `pick::NoInput` is only `crumbkit::NoInput`.
- crumbkit: `help::STREAM_LINE`, `BYTES_LINE`, `HEADED_LINE`, `text_line`,
  `children_line`, `Effects::line` and `Effects::writes_line` left the public
  documentation. They still compile, for crumbkit-markdown.
- crumbkit-test: breaking: the hidden re-export `crumbkit_test::Guide` is
  removed; use `crumbkit::Tool`.
- crumbkit: breaking: `Leaf::get_document` returns `Option<&LeafDocument>`.
  Reading that record replaces `Leaf`'s getters for the printed document, such
  as `is_stream`, `shape`, `problem` and `column_descriptions`
  ([behaviour/help]).
- crumbkit: breaking: `Row::CHILDREN` is `Option<Children>`, a const-built
  record that holds the field, `indent`, `spaced` and `help`, which replace
  `Row::CHILD_INDENT`, `Row::SPACED` and `Row::CHILDREN_HELP`
  ([behaviour/output/shapes]).
- crumbkit: breaking: `parse`, `parse_from` and `parse_to` take the command
  from the parsed type, so a tool writes `crumbkit::parse::<Cli>(&TOOL)`. A
  turbofish names only that type. `try_parse_to` still takes a `Command`. With
  a sink from `Sink::standard` it behaves as `parse` does.
- crumbkit: breaking: `try_parse` and `try_parse_from` are removed. Use
  `try_parse_to` with `Sink::standard` ([behaviour/parsing]).
- crumbkit: breaking: `help::Guide` is now `crumbkit::Tool`, composed of the
  `help::Help`, `tool::Failures` and `tool::Output` records, with the picker on
  `Tool`. `Guide::output_budget` is `tool::Output::budget`, and each getter is
  on the record that owns its field ([behaviour/adoption]).
- crumbkit-test: breaking: every check that took `&Guide` takes `&Tool`, and
  the `check_opt_outs` report and its JSON array say "declarations" where they
  said "customisations" ([behaviour/adoption]).
- crumbkit-test: breaking: the opt-outs report's id is `opt-outs/v2`, because
  its array is renamed ([behaviour/adoption]).
- crumbkit-test: breaking: `check_guide` is `check_help`, `Rule::GuideExamples`
  and `Rule::GuideDocument` are `Rule::HelpExamples` and `Rule::HelpDocument`,
  and the opt-out ids are `help/examples` and `help/document`
  ([behaviour/help/checks]).
- crumbkit: breaking: `Exit` and `RefusalContext` move from `crumbkit::help` to
  `crumbkit::tool` ([behaviour/adoption]).
- crumbkit: breaking: `Guide::documents` is now `Help::file_formats`, a name
  that says it registers file formats ([behaviour/schemas/commands]).
- crumbkit: breaking: `Output`, the handle of one run that `parse` returns, is
  now `Run`. `tool::Output`, the section of the `Tool` record, keeps its name
  ([behaviour/parsing]).
- crumbkit: breaking: `Stop::output` and `Refused::output`, which return that
  handle, are now `Stop::run` and `Refused::run` ([behaviour/parsing]).
- crumbkit: breaking: `Duration` is now `Elapsed`, so a handler that also
  uses `std::time::Duration` needs no alias ([behaviour/output/values]).
- crumbkit-process: breaking: `OverLimit` is `#[non_exhaustive]`, so a match
  on it ends with a wildcard arm ([behaviour/processes]).
- crumbkit-process: breaking: `Run` is now `RunOptions`, `Exit` is now `Outcome`
  and `Finished` is now `ChildFinished`, whose `exit` is now `outcome`, so a
  tool that imports crumbkit needs no alias for `events::Finished` or
  `help::Exit` ([behaviour/processes]).
- crumbkit: breaking: `CallArg` and `CallTarget` are `#[non_exhaustive]`, so
  a match on either ends with a wildcard arm.
- crumbkit: breaking: `RuntimeCodeError::Segment`'s `segment` field is the
  new `Segment` enum, whose `Display` gives the same words as the old
  string.
- crumbkit: breaking: `form::Step` is now `crumbkit::RecoveryStep`, so it no
  longer shares a name with the listing's `Step`.
- crumbkit-test: breaking: [`check_twins`] requires a twin and a declaration,
  and [`check_recoveries`] requires a declared start code, for a code in the
  `crumbkit` component that no crumbkit crate lists
  ([behaviour/checks/end-to-end], [behaviour/checks/recovery-chains]).

### Fixed

- crumbkit-process: a run whose child exits by itself while a line queue is
  full returns within `DRAIN_GRACE`, and the queue drops lines only after
  half of that time has passed ([behaviour/processes]).

## [0.1.1] - 2026-11-01

### Added

- crumbkit: a [`Listing`]'s JSON document holds its next steps under
  `next`, the same steps that the text prints ([behaviour/output/listings]).
- crumbkit: the `commands list` row of a group with goal headings lists
  them in a `goals` field, in help order ([behaviour/help/commands-list]).

## [0.1.0] - 2026-10-30

### Added

- crumbkit: [`Row`] marks a type that prints as one table row.
- crumbkit: [`Document`] is the typed id of a JSON document.
- crumbkit: [`Output`] adds the global flags `--json`, `--long`, `--full`
  and `--fields`, and [`finish`] prints a handler's result and returns the
  exit code.
- crumbkit: [`Page`] adds `--limit` and `--all` to one command.
- crumbkit: [`Listing`] holds one page of rows and the total, with an
  optional footer, note and next step.
- crumbkit: [`Call`] names a command by its path and renders it against the
  tool's command tree.
- crumbkit: [`Failure`], [`Recovery`], [`Code`], [`Spelling`] and [`Error`]
  form the failure model ([behaviour/failures]).
- crumbkit: [`Batch`] holds the rows and the failures of a per-id command,
  and [`fetch_each`] runs the per-id lookups on scoped threads.
- crumbkit: the `miette` feature adds `Failure::diagnostic` and converts a
  `miette::Report` into [`Error`] ([`report`]).
- crumbkit: with the `miette` feature, the JSON failure document holds the
  diagnostic's related diagnostics and a source excerpt for each label.
- crumbkit: [`parse`] parses the command line, prints help and refusals,
  and never exits the process.
- crumbkit: `Row::cell_style` gives a text table's cell a [`Style`], which
  shows only when standard output is a terminal that allows colour
  ([behaviour/output/styles]).
- crumbkit: `Row::SPACED` prints a blank line in text after a row that
  printed child lines, when another row follows ([behaviour/output/shapes]).
- crumbkit: [`help`] adds goal headings, help topics, and leaf examples and
  columns to help pages ([behaviour/help], [behaviour/help/examples]).
- crumbkit: [`commands`] gives a tool the `commands list` command
  ([behaviour/help/commands-list]).
- crumbkit: [`help::quote`] quotes one word for a POSIX shell.
- crumbkit: the [schemas] directory holds the JSON Schemas of the
  `<tool>/failure/v1` and `<tool>/commands-list/v1` documents
  ([behaviour/schemas]).
- crumbkit-usage: the new crate appends one line per run to a local usage
  log, which a tool starts with `crumbkit_usage::start()`, and holds the
  JSON Schema of the `crumbkit/usage/v1` document ([crumbkit-usage],
  [`usage`], [behaviour/usage-log]).
- crumbkit-usage: a run joins its caller's W3C trace
  ([behaviour/usage-log/trace-context]).
- crumbkit: [`trace::child_env`] passes a run's W3C trace to a child
  process ([behaviour/usage-log/trace-context]).
- crumbkit: the `tracing` feature runs `parse` and `finish` inside spans
  ([`trace`]).
- crumbkit-usage: `self usage` reports where callers waste effort from the
  usage log ([behaviour/usage-log/report]).
- crumbkit: a [`Listing`] can carry a summary that prints above its table
  ([behaviour/output]).
- crumbkit-test: the checks [`check_codes`], [`check_names`],
  [`check_grammar`], [`check_listings`], [`check_filters`],
  [`check_guide`] and [`check_help_sizes`] fail a test on a tool that
  breaks crumbkit's conventions ([behaviour/help/checks]).
- crumbkit-test: [`check_help_goldens`] and [`check_examples`] compare help
  pages and example output with golden files ([project/testing]).
- crumbkit-test: [`check_guide`] fails on two groups with one path.
- crumbkit-aliases: the new crate expands a person's command aliases and
  lists them ([crumbkit-aliases], [behaviour/parsing/aliases]).
- crumbkit: `Call::render` comes from the [`RenderCall`] trait, and
  `Call` holds its data without reading clap ([behaviour/adoption]).
- cargo-crumbkit: the new crate's `cargo crumbkit weigh --bin <NAME>`
  prints the bytes of each command's help pages and example output, and
  each path's total ([cargo-crumbkit], [behaviour/help/weight]). crumbkit-test's
  [`example_golden_name`] names each example's golden file.
- crumbkit: [`schemas`] gives a tool `schemas list`, which lists the JSON
  documents it prints, and `schemas show <ID>...`, which prints the JSON
  Schema of each ([behaviour/schemas/commands]).
- crumbkit: [`Document`] takes a one-line description, and each document's
  name is the path of the command that prints it, such as
  `crumbkit/commands-list/v1` ([behaviour/schemas]).
- crumbkit-test: [`check_schema_goldens`] pins the JSON Schema of each
  document a tool prints, [`check_document_ids`] checks each document's
  name, and [`check_mounts`] checks the paths of crumbkit's commands
  ([behaviour/schemas/commands]).
- crumbkit-usage: `self figures list` prints the figures of every command
  in the usage log, and `self usage --full` adds `help_before` to each
  command's figures ([`usage`], [behaviour/usage-log/report]).
- crumbkit-usage: `self usage` and `self figures list` take `--log <FILE>` to
  read a copy of a usage log ([behaviour/usage-log/report]).
- crumbkit-test: [`check_path_weights`] budgets the bytes of each path
  through a tool's help, 8,000 by default ([behaviour/help/checks]).
- cargo-crumbkit: `weigh --usage`, `--log` and `--since` add each
  command's runs, help pages read before it and 95th percentile output
  from a usage log ([cargo-crumbkit], [behaviour/help/weight]).
- crumbkit: `Output::is_json` says whether the caller asked for JSON, and
  `Output::progress_allowed` says whether a tool may draw progress
  ([`Output`], [behaviour/output]).
- crumbkit: [`events::ended`] records a tool's own exit number and output
  bytes for a run that never reaches `finish` ([behaviour/usage-log]).
- crumbkit-usage: `crumbkit_usage::start_with(Signals::Tool)` lets a tool
  handle SIGINT and SIGTERM itself while the usage log records the signal
  ([`usage`], [behaviour/usage-log]).
- crumbkit: [`Failure`] has `alternatives`, other repairs that print as
  extra `help:` lines and under `alternatives` in the failure document
  ([behaviour/failures]).
- crumbkit: `Call::value` adds an argument with a concrete value, such as
  `--author 'Le Guin'`, and rendering checks it against the tool's command
  tree ([`Call`], [behaviour/failures]).
- crumbkit: [`Prose`] holds a command's answer as text with a typed value
  and optional failures. Text output prints the text, and `--json` prints
  the value under `data` and the failures under `failures` ([behaviour/output]).
- crumbkit: [`help::RuntimeLeaf`] and `Guide::with_runtime_leaves` give
  examples to commands that a tool adds at run time ([behaviour/help]).
- crumbkit: `Guide::documents` declares [`help::FileFormat`]s, the formats
  of files that users write for a tool, and `schemas list` and
  `schemas show` serve their schemas ([behaviour/schemas/commands]).
- crumbkit: `Document::envelope` chooses a document's envelope: crumbkit's,
  or none, which prints the result alone ([behaviour/output]).

- crumbkit-test: [`check_opt_outs`] pins a tool's opt-outs and budgets,
  with each reason and what it costs an agent, in a text and a JSON golden
  file ([behaviour/adoption/opt-outs]).
- crumbkit: `Guide::exits` declares a tool's own exit codes, each an
  [`help::Exit`] with a meaning and optional commands, and the built-in
  `help exit-codes` topic lists crumbkit's codes and the tool's
  ([behaviour/failures/exit-codes]).
- crumbkit: each `commands list` row has `exits`, the declared codes that
  the command can return, and the text output ends with a note that names
  every code ([behaviour/help/commands-list]).
- crumbkit-test: [`check_exit_codes`] rejects a declared exit code that
  crumbkit owns or that a shell reports, a repeated code, a meaning that is
  not one line, and a command path that names no command ([behaviour/failures/exit-codes]).
- crumbkit-test: [`check_guide`] rejects a topic named `exit-codes`, which
  crumbkit's own topic replaces ([behaviour/help]).
- crumbkit: `Guide::root` names the command that callers run first, such as
  `crumbkit` under `cargo`, which answers `help` with the topics; cargo
  crumbkit sets it, and [`check_guide`] rejects a root that names no
  command ([behaviour/failures/exit-codes]).
- crumbkit: [`events::tolerated`] records the code of a failure that a run
  carried on past ([behaviour/usage-log]).
- crumbkit-usage: the usage record lists up to 8 codes that the run
  tolerated in `tolerated` ([behaviour/usage-log]).
- crumbkit-usage: the `self usage` summary counts the runs that tolerated each
  code, and each command's figures count the runs of each exit code from 3
  with its declared meaning ([behaviour/usage-log/report]).
- crumbkit: [`Effects`] declares a leaf's effects in the terms of MCP's
  tool annotations with `Leaf::effects`, and help and `commands list` show
  them ([behaviour/effects]).
- crumbkit: [`DryRun`] adds `--dry-run`. `parse` records the flag in
  `Output`, `Output::is_dry_run` reports it, the JSON document holds
  `dry_run: true` and the text ends with a dry-run line
  ([behaviour/effects]).
- crumbkit: [`Yes`] adds `--yes`. `Output::confirm` asks at a terminal,
  proceeds with `--yes`, and otherwise fails with the typed command plus
  `--yes` as its recovery ([behaviour/effects]).
- crumbkit: [`Call`] gains `Call::typed`, which repeats the words that the
  caller typed without a lookup in the command tree.
- crumbkit-test: [`check_effects`] requires effects on every visible leaf,
  `--yes` on destructive leaves, and crumbkit's `--dry-run` in place of a
  tool's own ([behaviour/effects]).
- crumbkit: [`Stream`] is the result type of a document whose command
  prints rows as they arrive ([behaviour/output/streams]).
- crumbkit: `stream` opens a [`Streaming`], which prints each row as it
  arrives as a table line or a JSON Lines document, and `Leaf::stream`
  declares it in help ([behaviour/output/streams]).
- crumbkit: `commands list` rows and `schemas list` rows hold `form`,
  which is `document` or `stream` ([behaviour/output/streams]).
- crumbkit-test: [`check_examples`] stops an example after 10 seconds and
  checks that each line of a `--json` example is a document with the
  leaf's id ([behaviour/output/streams]).
- crumbkit-child: the new crate's [`child::hand_over`] hands the terminal
  to a child process and returns its exit code. On Unix the tool ignores
  SIGINT and SIGQUIT from the moment the child starts until the tool ends
  ([crumbkit-child], [behaviour/output/child-processes]).
- crumbkit-child: the crate's codes are spelled `crumbkit::child::*`, and
  its own `codes::ALL` lists them ([crumbkit-child]).
- crumbkit-child: [`child::hand_over_json`] runs a child that prints JSON under
  `--json` and prints its output as the declared document, so `--fields`,
  `--long` and `--full` apply ([behaviour/output/child-processes]).
- crumbkit-child: Ctrl-C while a child holds the terminal ends only the
  child, and crumbkit-usage records the child's exit code in the run's line
  ([behaviour/output/child-processes]).
- crumbkit: `Guide::personal_aliases` makes the root's help name each
  personal alias that expands, and only a run that prints that help reads
  the aliases file ([behaviour/parsing/aliases]).
- crumbkit-aliases: `names` returns the names of the aliases file's entries
  that expand, for `Guide::personal_aliases` ([crumbkit-aliases]).
- crumbkit: `parse` asks the guide's [`Picker`] for a missing required
  argument's values when a person can answer, adds them and prints the run's
  command line on standard error ([behaviour/effects/pickers]).
- crumbkit: `Leaf::choices` names a source of choices for an argument, and
  `pick::from_rows` turns a command's rows into choices ([behaviour/effects/pickers]).
- crumbkit: [`NoInput`] adds the global `--no-input`, which stops pickers
  and makes `Output::confirm` fail without asking ([behaviour/effects/pickers]).
- crumbkit-usage: a run's line records `picked`, the number of arguments
  that a picker filled ([behaviour/usage-log]).
- crumbkit-test: [`check_effects`] requires `--no-input` from `NoInput` on a
  tool that can ask a question, unless the tool opts out of
  `Rule::NoInput` ([behaviour/effects/pickers]).
- crumbkit-test: [`check_guide`] fails on leaf choices that name no
  argument of the leaf.
- crumbkit: [`pick::Menu`] picks values from a numbered list that text
  narrows, using only the standard library ([behaviour/effects/pickers]).
- crumbkit: Windows is a tier-2 platform, which the scheduled lane builds
  and tests ([project/dependencies]).
- crumbkit-usage: the crate builds on Windows, where the log lives
  in `%LOCALAPPDATA%\<tool>`, or under `XDG_STATE_HOME` when it is an
  absolute path ([behaviour/usage-log]).
- crumbkit-child: on Windows, [`child::hand_over`] keeps the tool running on
  Ctrl-C or Ctrl-Break, and a child that Ctrl-C ended returns 130 and marks
  the line interrupted ([behaviour/output/child-processes]).
- crumbkit: help on Windows names the tool without `.exe`.
- cargo-crumbkit: `weigh --usage` finds the usage log on Windows
  ([behaviour/help/weight]).
- crumbkit: [`Failure`] has a `fields` method, and the JSON failure
  document holds the named values under `fields` ([behaviour/schemas]).
- crumbkit: a refused command line or `--fields` name holds the refused
  argument, value or subcommand under `fields` ([behaviour/failures]).
- crumbkit: [`Code::runtime`] builds a code known only at run time, and
  `Spelling::split` reads a code in `Spelling::COLONS` back into its
  segments ([behaviour/failures]).
- crumbkit: `Stop::exit` returns a stopped run's exit code as a number
  ([behaviour/parsing]).
- crumbkit: [`try_parse`], `try_parse_from` and `try_parse_to` return a
  refused command line unprinted as a [`Refused`], which holds the typed
  words, the parsed words and the refused word, and prints once
  ([behaviour/parsing]).
- crumbkit-test: `Recoveries::from_codes`, `Twins::from_codes` and
  `Unprovoked::from_code` take codes held by value, such as run-time codes
  ([behaviour/failures]).
- crumbkit-markdown: the new crate's `render` writes a Markdown reference
  of every command of a tool from its `commands list --all --json --full`
  document ([crumbkit-markdown], [behaviour/help/reference]).
- crumbkit: `Effects::line` and `help::STREAM_LINE` are public, so another
  rendering of help prints the effects and stream lines in help's wording
  ([`Effects`], [behaviour/help/reference]).
- crumbkit-test: [`check_command_reference`] fails a test when a tool's
  checked-in Markdown reference differs from the one crumbkit-markdown
  writes from its help, and `SNAPSHOTS=overwrite` rewrites it
  ([behaviour/help/reference]).
- cargo-crumbkit: `cargo crumbkit docs --bin <NAME>` writes the binary's
  Markdown command reference to `docs/commands.md` in its package, or to
  `--out <FILE>` ([cargo-crumbkit], [behaviour/help/reference]).
- crumbkit: [`codes`] makes crumbkit's own failure codes public constants
  and lists them in `codes::ALL`, so a tool's test can name them
  ([behaviour/failures]).
- crumbkit-test: [`check_recoveries`] runs failing command lines, follows
  each recovery they print and pins the chains in a golden report, and
  [`check_twin`] runs a refused command line beside one that succeeds
  ([behaviour/checks/end-to-end], [behaviour/checks/recovery-chains]).
- crumbkit-test: `Rule::Recoveries` and `Rule::SameCode` let a tool opt out
  of the recovery check ([behaviour/adoption/opt-outs]).
- crumbkit-test: [`check_recoveries`] fails on a placeholder that a field
  of the failure fills, and shows the fill in the report, unless an opt-out
  from `Rule::FieldValue` names the failing command ([behaviour/checks/recovery-chains]).
- crumbkit: `Guide::without_terminal_detection(reason)` turns terminal
  detection off, so help has no colour, `Output::progress_allowed` is false,
  and pickers and `Output::confirm` never ask. `get_without_terminal_detection`
  returns the reason ([behaviour/output/terminal]).
- crumbkit-test: [`check_opt_outs`] lists a guide without terminal detection
  as `terminal-detection/off`, with the tool's reason and its costs
  ([behaviour/output/terminal]).
- crumbkit-test: [`check_recoveries`] takes the tool's guide
  ([behaviour/checks/recovery-chains]).
- crumbkit: the `complete` feature adds [`complete`], which answers a
  shell's completion request when `COMPLETE` names the shell, and
  `complete_to`. It follows clap_complete's unstable API, so a minor release
  may change it ([behaviour/parsing/completion]).
- crumbkit: `Effects::replacing`, `Effects::all_or_none` and
  `Effects::per_item` declare a command's write guards, which help prints
  on a `Writes:` line and `commands list` writes under `writes`; a `const`
  that declares a guard on `Effects::read_only` fails to compile
  ([behaviour/effects/write-guards]).
- crumbkit: [`Expect`] adds `--expect <VERSION>`, and a target at another
  version fails with `crumbkit::version::conflict`, whose recovery runs the
  command that reads the target ([behaviour/effects/write-guards]).
- crumbkit-test: [`check_effects`] requires crumbkit's `--expect` on a
  replacing command and `all_or_none` or `per_item` on a write of many
  items, with the opt-outs `Rule::Expect`, `Rule::ExpectFlag` and
  `Rule::Items` ([behaviour/effects/write-guards]).
- crumbkit-markdown: the reference prints a command's `Writes:` line after
  its effects line ([behaviour/effects/write-guards]).

- crumbkit: [`finish`] and [`stream`] print at most an output budget of
  1 MiB on standard output in one run. `Guide::output_budget` sets another
  budget of any size, and `CRUMBKIT_OUTPUT_BUDGET` only lowers it ([behaviour/output/budget]).
- crumbkit: a listing or list past the output budget prints the rows that
  fit and is marked with `cut`. Other results past it fail with
  `crumbkit::output::over_budget` ([behaviour/output/budget]).
- crumbkit: [`Document`] gains `always_print_first`, which prints the
  first answer even past the output budget ([behaviour/output/budget]).
- crumbkit-test: [`check_output_budget`] runs each `--json` example with
  half the bytes it prints and checks that the tool cuts or refuses the
  result ([behaviour/output/budget]).
- crumbkit: a listing with no rows, and a stream that ends with none,
  print a note such as `note: no books match`.
  `Document::when_empty` changes the wording ([behaviour/output/listings]).
- crumbkit: `Page<N, MOST>` refuses a `--limit` above `MOST` with a
  recovery that runs `--all`, and the help and the footer name the bound
  ([behaviour/output/listings]).
- crumbkit-usage: the line of a run whose listing or stream had no rows
  holds `"empty": true` ([behaviour/usage-log]).
- crumbkit: [`Bytes`] is a result that `finish` prints unchanged as
  text, and with `--json` as `text` when it is UTF-8 or `base64` otherwise.
  A `Bytes` row field serializes the same way. `Shape::Bytes`
  describes it ([behaviour/output], [behaviour/schemas]).
- crumbkit: `--fields`, and `--long` without `--json`, are refused with
  exit code 2 for a [`Bytes`] result, which has no columns
  ([behaviour/output]).
- crumbkit: a [`Bytes`] result past the output budget is refused and never
  cut, and `--json` measures it with its base64 text ([behaviour/output/budget]).
- crumbkit: the help of a leaf that prints [`Bytes`] says how its output
  prints, and `help::BYTES_LINE` holds that line ([behaviour/output]).
- crumbkit: `Guide::json_layout(JsonLayout::Pretty { reason })` prints every
  whole JSON document indented by two spaces, and a stream keeps one
  document per line ([behaviour/output/json-layout]).
- crumbkit-test: [`check_opt_outs`] lists a guide's JSON layout as
  `json-layout/pretty`, with its reason and cost ([behaviour/output/json-layout]).
- crumbkit: [`Listing::uncounted`] and [`Page::uncounted`] build a listing
  from a source that the tool does not count. While more rows exist, its
  JSON document leaves out `total` and its footer reads `Showing 4 books,
  and more match.` ([behaviour/output/listings]).
- crumbkit: `Listing::singular` names one row, so an uncounted listing
  that shows one row reads `Showing 1 book, and more match.` Without a
  description, it reads `Showing 1 row` ([behaviour/output/listings]).
- crumbkit-test: `Examples::current_dir` sets the directory that each
  example run starts in, for [`check_examples`], [`check_output_budget`],
  [`check_twin`] and [`check_recoveries`] ([behaviour/checks/end-to-end]).
- crumbkit-test: [`check_examples`] gives an example the bytes of its
  `.stdin` file, such as `shelf-books-import.stdin`, on standard input, and
  fails on a `.stdin` file that names no example ([behaviour/checks/end-to-end]).
- crumbkit-test: [`check_examples`] replaces its own XDG paths with
  `[XDG_CONFIG_HOME]` and the like before it compares an output
  ([behaviour/checks/end-to-end]).
- crumbkit-test: `Allow::example` opts one example out of
  [`check_examples`] and [`check_output_budget`] by its words ([behaviour/adoption/opt-outs]).
- crumbkit-test: `Allow::option` opts one option of a command out of a
  filter rule of [`check_filters`], so each option keeps its own reason
  ([behaviour/adoption/opt-outs]).
- crumbkit: re-exports schemars as `crumbkit::schemars`, the version whose
  `Schema` crumbkit's API takes ([behaviour/schemas]).
- crumbkit: re-exports serde as `crumbkit::serde`, so a `Shown::json`
  override names `Serializer` without a serde dependency
  ([behaviour/output/values]).
- crumbkit: public getters let a tool's tests read a handler's result:
  `rows`, `total`, `get_summary` and `get_note` on [`Listing`], `rows`,
  `failures`, `left_out` and `get_note` on [`Batch`], and `value`,
  `failures` and `get_note` on [`Prose`] ([behaviour/adoption]).
- crumbkit-test: `Examples::xdg` and `Failing::xdg` name a fixture that
  the checks copy into each run's fresh XDG directories, so a failing
  command can find a plugin or cache there ([behaviour/checks/end-to-end]).
- crumbkit-test: `Examples::fresh_dir` names a fixture that the checks copy
  into a new working directory for each run, or once for each recovery
  chain, and example outputs show the copy's path as `[ROOT]` ([behaviour/checks/end-to-end]).
- crumbkit-test: `Failing::values` gives one recovery chain its own
  placeholder values, which win over every other source ([behaviour/checks/recovery-chains]).
- crumbkit-test: [`check_help_sizes`], [`check_help_goldens`] and
  [`check_path_weights`] take `Pages`, whose `Pages::binary` reads each
  page from the tool's binary, for a tool that builds its help at run
  time. A tool passes the same `Pages` to all three ([behaviour/help/checks]).
- crumbkit: [`ReadFailure`] carries the failure's fields, so a
  [`FailureReader`] gives crumbkit-test the values that fill a recovery's
  placeholders ([behaviour/checks/recovery-chains]).
- crumbkit-test: [`check_twins`] runs every twin of a tool and fails on a
  declared code that no twin refuses and `Twins::unprovoked` does not list
  ([behaviour/checks/end-to-end]).
- crumbkit-test: [`check_recoveries`] fails on a failure with a declared
  code that offers no `run`, `retry` or `hint` step, unless an opt-out from
  `Rule::NextStep` names the failing command ([behaviour/checks/recovery-chains]).
- crumbkit-test: [`FailureReader`] and `Examples::failure_reader` let a
  tool that prints its own failures give the twin, example and recovery
  checks its failures ([behaviour/failures/excerpts-and-readers]).
- crumbkit-test: [`Allow::untwinned`] opts a declared code out of its twin
  with the `Failing` that provokes it, and [`check_twins`] runs that line
  ([behaviour/checks/end-to-end], [behaviour/adoption/opt-outs]).
- crumbkit-test: [`Failing::env`] sets or removes environment variables
  for a failing line and its chain, and [`Twin::variable`] makes a twin
  that differs by one variable ([behaviour/checks/end-to-end], [behaviour/checks/recovery-chains]).
- crumbkit: [`command_path`] returns the path of the command that a tool's
  words name, reading options as [`parse`] does, without building the
  tree ([behaviour/help]).
- crumbkit: `Exit::failures` lists the failure codes that end a run with
  the tool's exit code ([`help::Exit`], [behaviour/failures/exit-codes]).
- crumbkit-test: [`check_exit_codes`] rejects a failure code that two
  exits list, and [`check_twins`] rejects a listed code that no `CODES`
  list holds ([behaviour/failures/exit-codes]).
- crumbkit: `Guide::codes` takes [`help::Rename`] values, each of which
  prints the tool's own code in place of one of crumbkit's failure codes.
  `Guide::printed` and `Guide::failure_exit` return the printed code and
  the exit code of a failure ([behaviour/adoption/declarations]).
- crumbkit-test: `Rule::SharedExit` lets a tool declare the exit code 1 or
  2 with a stated reason, and [`check_exit_codes`] reports a crumbkit code
  that the guide renames twice and two renames to one code of the tool
  ([behaviour/failures/exit-codes], [behaviour/adoption/declarations]).
- crumbkit-test: [`check_twin`] and [`check_recoveries`] fail a run that
  exits otherwise than `Guide::failure_exit` decides for its first failure,
  so an unlisted failure exits 1 and a usage refusal 2 by default
  ([behaviour/failures/exit-codes]).
- crumbkit: `Leaf::passes_on_exit` declares that a command passes on a
  program's exit code. Help and `help exit-codes` say so, and the run
  checks then accept any code but 0 for an unlisted failure ([behaviour/output/child-processes]).
- crumbkit-test: [`RuntimeFailing`] builds failing lines from a code,
  words, paths, input, values and variables that a test gets at run time,
  reuses its settings across lines with `line`, and gives a `Failing`, a
  `Twin` or an `Allow::untwinned` opt-out ([behaviour/adoption]).
- crumbkit: a failure field can hold null, a list or an object, built
  with `FieldValue::list`, `FieldValue::object` or an `Option`, and the
  failure document holds it as a JSON value ([behaviour/schemas]).
- crumbkit: [`Row`] gains `PROBLEM`, which names the field that marks
  a row as reporting a problem ([behaviour/output/listings]).
- crumbkit: a leaf whose row type names a problem field prints a
  `Problems:` line in `-h` and `--help` ([behaviour/output/listings]).
- crumbkit-test: [`check_guide`] fails when a row type's problem field is
  not one of its `COLUMNS`, or when its type has no value that means no
  problem ([behaviour/output/listings]).
- crumbkit: [`Row`] gains `is_problem`, which a row type with a
  computed status overrides in place of a duplicate problem column. Its
  default reads the field that `PROBLEM` names ([behaviour/output/listings]).
- crumbkit: [`help::ViewFlag`] names `--fields`, `--long` and `--full`,
  and `Leaf::offers` reports whether a leaf's document can use one
  ([behaviour/output]).
- crumbkit-test: [`check_guide`] fails on an example that types a view flag
  that its leaf does not offer ([behaviour/output]).
- crumbkit-test: [`check_guide`] fails on a leaf whose effects change
  something and that declares no document, unless it passes on a program's
  exit code, because crumbkit refuses an unusable view flag only after the
  change ([behaviour/output]).
- crumbkit: [`complete_with`] answers a shell's completion request under a
  variable that the tool names, and the registration script and the usage
  log use that name ([behaviour/parsing/completion], [behaviour/adoption/declarations]).
- crumbkit: `Leaf::refusal_alternatives` takes a function that builds
  calls from a refused command line naming the leaf, such as the corrected
  line. The first call whose line parses becomes the recovery, before `-h`
  ([behaviour/adoption/declarations]).
- crumbkit: with `Guide::dashed_forms`, a command named in another style,
  such as `reading_lists`, also answers to its dashed form, such as
  `reading-lists`, in [`parse`], completion and [`command_path`], and
  [`dashed_form`] returns that form ([behaviour/adoption]).
- crumbkit: [`is_dashed`] reports whether a name is lowercase letters and
  digits in words joined by single dashes, the form of a command's name in
  crumbkit's grammar, and crumbkit-test's checks call it.
- crumbkit: `RuntimeLeaf::refusal_alternatives` gives a command that a
  tool adds at run time the alternatives that a refusal of its line offers
  ([behaviour/help]).
- crumbkit: `RuntimeLeaf::document` declares the document that a command
  added at run time prints, so its help lists the columns and `commands
  list` and `schemas list` describe it as a `const` leaf with that document
  ([behaviour/help]).
- crumbkit-test: `RuntimeFailing::at` makes a place that holds a working
  directory and no command line, and `RuntimeFailing::get_dir` returns its
  directory ([behaviour/adoption]).
- crumbkit-test: `RuntimeFailing::variable_twin` makes a variable twin
  from a variable name that the test builds at run time ([behaviour/checks/end-to-end]).
- crumbkit: [`complete_with_words`] passes the words of the shell's command
  line after the program name to the function that builds the command, so
  completers can depend on an earlier flag such as `-C <DIR>` ([behaviour/parsing/completion]).
- crumbkit: `Guide::refusal_alternatives` takes a function that builds
  refusal alternatives for every command whose leaf sets none, and a leaf's
  own function replaces it ([behaviour/adoption/declarations]).
- crumbkit-test: [`check_opt_outs`] lists the guide's refusal alternatives
  once under customisations ([behaviour/adoption/declarations]).
- crumbkit: `Output::room` returns a `Room` whose `has_room` measures a
  batch's rows in the format the run prints and returns true until the
  batch holds a row, so a handler stops fetching keys whose rows would not
  print ([behaviour/output/budget]).
- crumbkit: `Call::all` adds an argument that takes every value of a
  list field of the failure in one run, which the `run` step names in
  `all`. Rendering refuses an argument that takes one value or a placeholder
  beside it ([behaviour/schemas]).
- crumbkit-test: [`check_recoveries`] follows a `run` step with `all` once,
  with every value of the named field, and accepts the same code again when
  fewer values are left ([behaviour/checks/recovery-chains]).
- crumbkit-test: `Pages::clap` reads each help page as clap prints it, so
  the help checks run on a tool that parses with clap alone ([behaviour/help/checks]).
- crumbkit-test: `PathBudgets::help_only` budgets each path by its `-h`
  pages alone, for a tool without example golden files ([behaviour/help/checks]).
- crumbkit-test: crumbkit-test re-exports `Guide`, so a tool without a
  crumbkit dependency can run `check_names` and `check_grammar` ([behaviour/adoption]).
- crumbkit-derive: the new crate's `#[derive(Failure)]` writes a
  [`Failure`] impl and a `CODES` list from `#[failure(...)]` attributes.
  The `derive` feature of crumbkit re-exports it ([crumbkit-derive],
  [behaviour/failures/derive]).
- crumbkit: [`Error::unclassified`] holds an error that the tool did
  not classify, such as one from an error library, with the code
  `crumbkit::report::unchecked` and no next step ([behaviour/failures]).
- crumbkit: [`codes`] gains `REPORT_UNCHECKED`, the code of an unclassified
  error and of a converted `miette::Report`, and `codes::ALL` lists it.

- crumbkit: a batch failure holds the `key` it failed on and that key's
  `index` in JSON, and prints a `key:` line in text. The failure document's
  schema holds both as optional fields ([behaviour/output]).
- crumbkit: the over-budget failure that ends a batch holds `left_out_from`,
  the index of the first key left out ([behaviour/output/budget]).
- crumbkit: [`events::observe`] installs one run observer for the process,
  which `parse`, `finish`, streams and child processes tell what the run
  did, and the usage log is such an observer ([`events`], [behaviour/run-observer]).
- crumbkit: `FieldValue::from_json` reads a failure field back from a
  `serde_json::Value`, and returns `None` for a number that `FieldValue`
  cannot hold, such as a fraction ([behaviour/adoption]).
- crumbkit: `Leaf::codes` renames crumbkit's codes for the runs of one
  command, which read the leaf's renames before the guide's. A leaf cannot
  rename `crumbkit::cli::usage` ([behaviour/adoption/declarations]).
- crumbkit-test: [`check_exit_codes`] reports a leaf that renames one code
  twice, a tool code that renames of two crumbkit codes share across the
  guide and its leaves, and two exits that a leaf's renames make list one
  code ([behaviour/adoption/declarations]).
- crumbkit-test: [`check_opt_outs`] lists each leaf's code renames as
  customisations of the leaf's command ([behaviour/adoption/declarations]).
- crumbkit: `Headed` and `Document::headed` mark a batch whose rows
  hold bytes, and `finish` prints each row's bytes as `head` prints files,
  under a `==> KEY <==` header when there are several keys
  ([behaviour/output]).
- crumbkit: each answer of a headed batch's text prints whole within the
  output budget, and one failure names the answers past the budget
  ([behaviour/output/budget]).
- crumbkit: the JSON of a headed batch holds every field of each row unless
  `--fields` names some. `--fields` needs `--json`, and a headed leaf offers
  neither `--long` nor `--full` ([behaviour/output]).
- crumbkit: the help of a headed leaf ends with an `Output:` line and lists
  its JSON fields, including `text` and `base64`, under a heading naming
  `--fields`. `commands list` gives it the form `headed`, and
  crumbkit-markdown's reference prints both ([behaviour/help]).
- crumbkit: `commands list` gives a leaf that prints [`Bytes`] the form
  `bytes`, and crumbkit-markdown's reference prints its `Output:` line as
  help does ([behaviour/help]).
- crumbkit-test: [`check_guide`] fails a headed leaf whose row does not
  flatten its `Bytes` field ([behaviour/help/examples]).
- crumbkit-test: [`check_output_budget`] also runs the text examples of a
  headed leaf with half the bytes they print ([behaviour/output/budget]).
- crumbkit-test: [`check_guide`] fails a leaf whose batch is not headed and
  whose row type has no `Row::COLUMNS` ([behaviour/help/examples]).
- crumbkit: `Output::new` and the builders `json`, `fields`, `long` and
  `full` build the output flags for a tool that defines them in its own
  parser, and `finish` checks them as parsed flags ([behaviour/output]).
- crumbkit: a row type that sets [`Row`]`::WHOLE` prints every field
  of each row with `--json`, without `--full`, and `--fields` prints
  `null` for a field that a row leaves out ([behaviour/output]).
- crumbkit-test: [`check_guide`] fails a row type that sets `Row::WHOLE`,
  names no columns and has fields, and [`check_document_ids`] requires an
  opt-out from `documents/rows-whole` for a leaf whose row type sets
  `Row::WHOLE` ([behaviour/adoption/opt-outs]).
- crumbkit: a [`Row`] that declares `LINE` and `text_line` prints each row
  as its own line in text, with no header. `--long` and `--fields` print the
  table, and help prints a `Text:` line ([behaviour/output]).
- crumbkit: `commands list` gives each command a `line` field, and
  crumbkit-markdown's reference prints the `Text:` line as help does
  ([behaviour/help/commands-list]).
- crumbkit: a row type that sets `Row::WHOLE` and declares `Row::LINE` may
  name no columns. Its text prints each row's own line, and `--fields`, and
  `--long` without `--json`, are refused for it ([behaviour/output]).
- crumbkit: `finish` and `stream` fail to compile for a whole row type
  without columns and without a `LINE`, and [`check_guide`] fails a batch
  of it ([behaviour/output]).
- crumbkit-test: [`check_guide`] fails a `Row::LINE` that is not one
  non-empty line or that belongs to a headed leaf, and [`check_opt_outs`]
  lists a `text-line` customisation ([behaviour/help/examples]).

- crumbkit: [`Prose`] and [`Batch`] take a `note`, which text prints on
  standard error where a listing's note prints, before any failures, and
  which the JSON document leaves out ([behaviour/output/listings]).
- crumbkit: `Sink::styled` makes a [`Sink`] ask for styles, and with the
  new `color` feature `parse_to` writes help to it with clap's styles.
  `parse` styles its sink when standard output is a terminal
  ([behaviour/parsing], [behaviour/output/terminal]).
- crumbkit: [`help::Group`]`::compact` makes a group's `-h` list each goal's
  subcommand names on one line, such as `Read:  list, show`, while `--help`
  keeps the full list ([behaviour/help]).
- crumbkit: `Exit::range` declares a range of exit codes with one meaning
  for a command that passes on another program's code, and `help
  exit-codes`, the `commands list` note and the reference print it as
  `124-125` ([`help::Exit`], [behaviour/failures/exit-codes]).
- crumbkit: each exit of a `commands list` row has `last`, the last code of
  a range, which equals `exit` for a single code
  ([behaviour/help/commands-list]).
- crumbkit-test: [`check_exit_codes`] fails a range that starts below 3,
  ends before it starts, lists failure codes or holds a code that another
  declaration holds ([behaviour/failures/exit-codes]).
- crumbkit-test: an opt-out from `Rule::GuideExamples` lets
  [`check_guide`] pass a command without an example, and every command
  below it, for a stated reason ([behaviour/help/examples],
  [behaviour/adoption/opt-outs]).
- crumbkit-test: an opt-out from `Rule::GuideDocument` lets
  [`check_guide`] pass a leaf that changes something and declares no
  document, and every leaf below it, for a stated reason
  ([behaviour/help/examples], [behaviour/adoption/opt-outs]).
- crumbkit: `Refused::error` returns clap's error for a refused command
  line, so a tool reads its kind and context, such as the argument that
  conflicted or was repeated ([behaviour/parsing]).
- crumbkit: `Stop::printed` returns a [`Printed`] that says whether help,
  the version, a topic, a refusal or a picker's failure printed before
  `parse` ended the run ([behaviour/parsing]).
- crumbkit: `Refused::path`, `Refused::flags` and `Refused::value` return
  the path to the deepest command, the ids of the flags typed and the last
  value of an option, such as a global `--format` ([behaviour/parsing]).
- crumbkit: an [`Age`] row field prints a compact age such as `3h` in the
  text table and a stream's text lines, and an RFC 3339 time in JSON
  ([behaviour/output]).
- crumbkit: `Stop::path`, `Stop::flags` and `Stop::value` return the path,
  the flags typed and an option's value of a run that `parse` ended, such
  as after a help page, as `Refused` does ([behaviour/parsing]).
- crumbkit: `Row::CHILDREN` and `Row::child_lines` print a row's children
  as indented lines under it in text, while compact JSON keeps the field,
  and help, `commands list` and crumbkit-test describe and check it
  ([behaviour/output]).
- crumbkit: `Leaf::refusal_hint` and `Guide::refusal_hint` let a refused
  command line recover with the tool's own sentence, before `-h` and the
  tool's calls, and `RefusalContext::command` returns the leaf's command
  ([behaviour/failures]).
- crumbkit: `Refused::as_json` fixes whether a refusal that the tool prints
  is the JSON failure document on standard output or text on standard
  error, whatever the words said ([behaviour/parsing]).
- crumbkit: a refusal and its group page carry clap's styles on standard
  error at a terminal or with `CLICOLOR_FORCE`, never under `NO_COLOR`, and
  `Sink::styled_errors` asks for them on a tool's own sink
  ([behaviour/parsing]).
- crumbkit: `Listing::capped` marks a listing whose tool read only part of
  its source, so its footer gives the rows read as a lower bound and its
  JSON document leaves out `total` ([behaviour/output/listings]).
- crumbkit: `Sink::fitted` gives a tool's own sink a width, and
  `finish_to` fits a text table to it as `finish` fits one to the terminal.
  `Sink::fitted_width` reads it ([behaviour/output/terminal]).
- crumbkit: `Row::CHILD_INDENT` sets the number of spaces before each child
  line, 2 by default, so a type that sets 0 prints an identifier that a
  reader copies whole at column 1 ([behaviour/output/shapes]).
- crumbkit: `Row::CHILDREN_HELP` sets the description of child lines that
  help, `commands list` and the Markdown reference print after
  `Children: `, and the default sentence no longer says "indented" at an
  indent of 0 ([behaviour/output/shapes]).
- crumbkit: `Document::only_problems` makes a listing's default text list
  only the rows that report a problem, while `--long`, `--fields` and
  `--json` list every row, and help prints a `Rows:` line
  ([behaviour/output/listings]).
- crumbkit: `Row::long_child_lines` gives the child lines that the text
  prints under `--long`, and defaults to `Row::child_lines`
  ([behaviour/output/shapes]).
- crumbkit: `Listing::long_note` sets a note that the text prints on
  standard error only under `--long`, and `Document::long_noted` lets the
  command offer `--long` without long columns ([behaviour/output/listings]).
- crumbkit: `Leaf::prints_no_result` declares a command that prints no
  result, such as a server that runs until interrupted. Help and `parse`
  offer it no view flag, `--json` still prints its failure, and help prints
  an `Output:` line ([behaviour/output/shapes]).
- crumbkit-usage: `extend` lets a tool add value-free facts of its own to
  the run's line under `facts`: counts, declared `Label`s and the time
  waited on another system ([behaviour/usage-log]).
- crumbkit: `Age::compact` prints a duration that the tool measured, such
  as with `Instant::elapsed`, in the compact age form of an [`Age`] column,
  such as `3s` or `2w`.
- crumbkit: [`Shown`] marks a value type that prints its `Display` in text
  and a form of its own in JSON, and `crumbkit::shown!` writes its
  `Serialize` and `JsonSchema` ([behaviour/output/values]).
- crumbkit: a [`Duration`] row field prints `300ms`, `1.9s` or `4m 10s`
  in text and an ISO 8601 duration such as `PT4M10S` in JSON.
- crumbkit: [`Bytes`] implements `Display`, which writes UTF-8 bytes as
  text and other bytes as `<N bytes>`.
- crumbkit: `Field::shown` puts a value type's JSON form in a failure's
  `fields`.
- crumbkit-usage: `self usage` reports `mostly waiting` for a slow command
  whose slow runs spent half their time or more waiting
  ([behaviour/usage-log/report]).
- crumbkit: `Listing::step` adds a [`Step`], a `Next:` sentence followed
  by commands indented by two spaces. A step names the tool's commands as
  a [`Call`] and another program's through a declared [`Program`]
  ([behaviour/output/listings]).
- crumbkit: `Row::in_default_text` chooses which rows the default text of
  a listing lists, while `--long`, `--fields` and `--json` list every row.
  It returns true by default, and a row that reports a problem is always
  listed ([behaviour/output/listings]).
- crumbkit: `Guide::root_verbs` declares the verbs that sit directly under
  a tool's root, with one reason, and root help lists them under the
  heading `Verbs`. A guide that declares none keeps the root help it had
  ([behaviour/help/headings]).
- crumbkit-test: [`check_grammar`] passes each root verb that the guide or
  `Allow::root_verbs` declares without an opt-out, and fails a resource
  that answers to a root verb's word and a stale or repeated declaration
  ([behaviour/adoption/declarations]).
- crumbkit-test: [`check_opt_outs`] lists a root-verbs declaration with its
  reason as a customisation ([behaviour/adoption/declarations]).
- crumbkit: `Example::needs` names the preconditions of an example, such
  as `docker`, which help and `commands list` do not show
  ([behaviour/checks/end-to-end]).
- crumbkit-test: `Examples::provides` names the preconditions that a test
  run provides. [`check_examples`] and [`check_output_budget`] skip an
  example whose preconditions the run lacks and keep its golden files
  ([behaviour/checks/end-to-end]).
- crumbkit-test: [`check_examples`] writes one line for each example that
  it skips for a precondition, [`check_guide`] still parses the example,
  and [`check_opt_outs`] lists it among the customisations
  ([behaviour/checks/end-to-end]).

### Changed

- crumbkit: breaking: `Stop::code` is now `Stop::exit_code`, and
  `Stop::number` and `Refused::number` are now `Stop::exit` and
  `Refused::exit`, the name that `Finished::exit` and `Observer::ended`
  use ([behaviour/parsing]).
- crumbkit: breaking: the observer event `events::Refused` is now
  `events::RefusalEvent`, so it no longer shares a name with
  `crumbkit::Refused`. It and `events::Finished` drop `#[non_exhaustive]`,
  which their private fields made redundant ([behaviour/run-observer]).
- crumbkit: breaking: [`Duration`] keeps its field private. A tool builds
  one with `Duration::new` or `From` and reads it with `Duration::get`
  ([behaviour/output/values]).
- crumbkit: breaking: `Rows::rows`, `Rows::total` and `Rows::failures` are
  documented, and the other hidden members of `Rows` move to a sealed
  supertrait, so a tool can no longer call them ([behaviour/adoption]).
- crumbkit: breaking: the hidden getter `Document::always_prints_first` is
  now `Document::get_always_print_first`, after the builder
  `always_print_first` and the `get_` getters of `Guide` and `Leaf`.
- crumbkit: breaking: `RuntimeCodeError::Segment` is `#[non_exhaustive]`,
  so a match on it ends with `..` ([behaviour/failures]).
- crumbkit: breaking: the hidden `crumbkit::shown::__serde` is gone. The
  `shown!` macro names serde through the public `crumbkit::serde`
  ([behaviour/output/values]).
- crumbkit-usage: breaking: `Facts` no longer implements `Default`, so a
  tool cannot build one, as its documentation says ([behaviour/usage-log]).
- crumbkit-test: `UnreadableGolden` and the re-export of crumbkit's `Guide`
  are hidden from the documentation, and so are cargo-crumbkit's library
  items. A tool names `Guide` from crumbkit.
- crumbkit: `Code::new` and `Code::runtime` accept hyphens between words
  in a segment, such as `book-club::gate::unmet`. A hyphen may not lead,
  trail or follow another hyphen. Before, a segment allowed only lowercase
  ASCII letters, digits and underscores ([behaviour/failures]).
- crumbkit: a [`Listing`] summary prints each line of its `Display`
  above the table, escaped as a table cell is, and a final line feed adds
  no empty line. Before, the text printed unescaped
  ([behaviour/output/listings]).
- crumbkit: a text table cell with `Style::Error` shows in bold red at a
  terminal, the style of a refusal's `error:` label. Before, it showed in
  plain red ([behaviour/output/styles]).
- crumbkit: a [`Listing`] with a summary and no rows prints the summary
  without a header in text. Before, it printed the header under the
  summary ([behaviour/output/listings]).
- crumbkit: `--json --long` and `--json --full` print the `--json` output
  and a note where JSON holds the whole result: prose, bytes, headed,
  unenveloped and whole-row documents and streams. Before, crumbkit refused
  them, or stayed silent for unenveloped long columns ([behaviour/output/shapes]).
- crumbkit: a row whose `CHILDREN` field holds plain strings now prints
  those strings as child lines by default. Before, the default
  `Row::child_lines` printed no lines. A field of value types prints each
  value's text the same way.
- crumbkit: text output escapes each Unicode format character, such as a
  bidirectional override or a zero-width space, as it escapes control
  characters, in table cells, rows' text lines, failures, headed keys and
  picker labels ([behaviour/output]).
- crumbkit: a document's JSON Schema describes what the tool prints. A field
  skipped when empty is optional, a field always printed is required even
  with a serde default, and a row requires only its columns
  ([behaviour/schemas]).
- crumbkit: the schema of a document that prints only the row's columns
  admits null for a column that the row type skips when it is empty, and
  that column stays optional ([behaviour/schemas]).
- crumbkit: [`Output::new`] returns `Result<Output, Stop>` and refuses
  `--full` without `--json` and `--fields` with `--long` or `--full`
  before the handler runs; [`finish`] and [`stream`] no longer refuse
  them ([behaviour/output]).
- crumbkit: [`Output::new`] and `Output::new_to` take the command's
  [`DryRun`] after the view flags, so an `Output` knows its dry run from
  the start ([behaviour/effects]).
- crumbkit: the `derive` feature re-exports `#[derive(Failure)]` from
  crumbkit-derive itself, and the `miette` feature holds `Failure::diagnostic`
  and the conversion of a `miette::Report`, which the removed crumbkit-core
  held behind features of its own ([behaviour/failures/derive]).
- crumbkit: a tool sets its code spelling once with `Guide::spelling`,
  which defaults to `Spelling::COLONS`. [`parse`], [`finish`], [`stream`],
  `hand_over` and crumbkit-test's checks no longer take a `Spelling`, and
  [`check_codes`] takes the guide ([behaviour/failures]).
- crumbkit: a batch whose document does not set `always_print_first`
  refuses a first answer that passes the output budget alone with its own
  failure, and names every later answer in the one over-budget failure, in
  text and JSON ([behaviour/output/budget]).
- crumbkit: a tool's output names the tool where it named crumbkit. A tool
  named `shelf` prints `shelf/failure/v1` and `shelf::cli::usage`, and reads
  `SHELF_OUTPUT_BUDGET` in place of `CRUMBKIT_OUTPUT_BUDGET`
  ([behaviour/failures]).
- crumbkit: `ToolName` spells crumbkit's codes, document ids and
  variables with a tool's name, and `Spelling::for_tool` prints codes with
  it. A hyphen stays in an id and becomes `_` in a code. A variable
  starts with `_` before a leading digit.
- crumbkit-test: the checks expect the tool's names in place of
  `crumbkit/...` ids and `crumbkit::` codes. The recovery check follows
  crumbkit's and its add-on crates' codes in the tool's component, and
  the checks fail only on crumbkit's own warnings.
- crumbkit-usage: the usage log records `<tool>/usage/v1`, self-usage serves
  `<tool>/self-usage/v1`, and the report reads records under any component.
  The checked-in record schema accepts any tool's id.
- crumbkit-child: the hand-over failure codes print with the tool's
  component, such as `shelf::child::failed`.
- crumbkit-aliases: the aliases failure code prints with the tool's
  component, such as `shelf::aliases::unreadable`, and the new `codes`
  module lists it.
- crumbkit-markdown: the reference reads a `commands-list/v1` document under
  any component, and its header no longer names crumbkit.
- cargo-crumbkit: `weigh --usage` and `docs` read the `self-figures-list/v1`
  and `commands-list/v1` documents that a tool prints under its own name.
- crumbkit: [`parse`] returns the tool's type and an [`Output`] that holds
  the command tree, the typed words and the leaf's code renames. A tool
  flattens [`ViewFlags`] in place of `Output` ([behaviour/parsing]).
- crumbkit: [`Page`] refuses 0, a word or a negative `--limit` with a
  sentence that states the range, such as `--limit takes a whole number
  from 1 to 100` ([behaviour/output/listings]).
- crumbkit: a tool that parses with clap alone builds its [`Output`] with
  `Output::new(view, dry_run, command, guide, args)`, which finds the leaf
  that the argv names, so the run prints that leaf's code renames
  ([behaviour/adoption/declarations]).
- crumbkit: `Output::print_failure`, `Output::failure_exit`,
  `Output::listed_exit`, `Output::refuse_view` and
  `Output::refuse_fields_for_text` are public, so a crate that prints a
  response without [`finish`] prints failures, chooses exit codes and
  refuses view flags as `finish` does ([`Output`]).
- crumbkit: [`Sink`]`::standard` is public, so such a crate prints to the
  standard streams without opening them itself.
- crumbkit: [`events`]`::handed_over`, `taken_back`, `interrupted` and
  `handles_interrupt` are public and need no feature, so a crate that hands
  the terminal to a child reports it to the observer
  ([behaviour/run-observer]).
- crumbkit-test: [`check_twins`] needs no twin and no declaration for a
  code in the `crumbkit` component that `crumbkit::codes::ALL` does not
  list, such as crumbkit-child's `crumbkit::child::not_found`, and
  [`check_recoveries`] follows the recovery of such a code
  ([behaviour/checks/end-to-end], [behaviour/checks/recovery-chains]).
- crumbkit: `Exit::covers` is public, so crumbkit-usage can give each exit
  code in its reports its meaning ([behaviour/failures/exit-codes]).
- crumbkit: [`complete_to`] takes the function that builds the command from
  the typed words in place of a built command ([behaviour/parsing/completion]).
- crumbkit-test: [`check_opt_outs`] lists code renames,
  exits of crumbkit's codes, passes-on-exit leaves and refusal alternatives
  under a customisations section without reasons, as a `customisations`
  JSON array, and leaves the section out when empty ([behaviour/adoption/declarations]).
- crumbkit: [`finish`], batches and [`Streaming`] exit with the code that
  the guide declares for the run's first failure, and the usage log and
  the `crumbkit.finish` span record that number ([behaviour/failures/exit-codes]).
- crumbkit-test: [`check_twin`] takes the tool's guide as its first
  argument ([behaviour/checks/end-to-end]).
- crumbkit-test: [`check_recoveries`] fills a placeholder from the `fields`
  of the failure that offers the step before it reads `Recoveries::values`
  ([behaviour/checks/recovery-chains]).
- crumbkit-test: [`check_recoveries`] fills each placeholder inside a word,
  such as `<plugin>.<capability>`, and keeps the text between them
  ([behaviour/checks/recovery-chains]).
- crumbkit: the help text of `--json` reads `Print the result as a JSON
  document` and no longer names a layout.
- crumbkit-test: when the guide sets `JsonLayout::Pretty`, [`check_examples`]
  requires a `--json` example of one result to print one indented document
  ([behaviour/output/json-layout]).
- crumbkit-test: [`check_output_budget`], [`check_twin`],
  [`check_recoveries`] and [`check_examples`] read an indented JSON document
  as well as a document on one line.
- crumbkit-usage: a run whose `COMPLETE` variable asks for shell
  completion writes no line ([behaviour/parsing/completion]).
- crumbkit: a build with debug assertions writes a `warning:` line on
  standard error for each recovery call of a failure that does not render,
  with the reason ([behaviour/failures]).
- crumbkit: a guided list ends each description with the command's visible
  aliases, as clap's `Commands:` list does ([behaviour/help]).
- crumbkit-test: [`check_names`] takes the tool's guide and fails on a
  guide that names personal aliases unless an opt-out of
  `Rule::PersonalAliases` covers the root ([behaviour/parsing/aliases]).
- crumbkit: a guided command's help prints the tool's own `before_help`
  and `before_long_help` above the goal list ([behaviour/help]).
- crumbkit-test: [`Examples`] borrows its paths for a lifetime, so a test
  can build one from a path it computes at runtime.
- crumbkit: each argument row of `commands list` has a `one_of` field that
  names the arguments that can be given in its place: the other members of
  its required groups and, for a required argument, the arguments it
  conflicts with ([`commands`]).
- crumbkit-test: [`check_listings`] accepts a `show` command whose ids sit
  in a required argument group.
- cargo-crumbkit: `weigh` prints `long_help` only with `--long`
  ([behaviour/help/weight]).
- crumbkit: `Output::command`, `commands::list`, `schemas::list` and
  `schemas::show` take `&mut Output`, and `Output::set_command` no longer
  builds the command tree, so a run builds only the commands it reads
  ([behaviour/adoption]).
- crumbkit: [`finish`], `finish_to`, [`stream`] and `stream_to` take the
  [`Output`] by value, so a second `finish` with one `Output` does not
  compile, and a `Streaming` owns its view and command tree
  ([behaviour/output]).
- crumbkit: `Output::budget` returns the whole output budget, because an
  `Output` prints one result ([behaviour/output/budget]).
- crumbkit-child: [`child::hand_over`] takes the `Output` by value, as
  `finish` does ([behaviour/output/child-processes]).
- crumbkit-aliases: `list` takes `&mut Output`, because it builds the
  tool's command tree when it runs.
- crumbkit: [`parse`] returns a [`Stop`] after help, the version or a
  refusal, which holds the exit code and an `Output` ([behaviour/adoption]).
- crumbkit: `<tool> help` prints what `<tool> --help` prints, whose
  `Topics:` line names each topic ([behaviour/help]).
- crumbkit: run observers hear of a refusal when it prints, so a refusal
  that the tool answers itself reports no `refused` event
  ([behaviour/run-observer]).
- crumbkit-test: [`check_grammar`], [`check_names`], [`check_listings`],
  [`check_filters`] and [`Examples`] take opt-outs, each an [`Allow`] that
  names one rule, a command and a reason, in place of exempt command paths
  ([behaviour/adoption/opt-outs]).
- crumbkit-test: [`check_grammar`] passes a leaf directly under the root,
  a resource name or a command's own `--dry-run` that an opt-out names
  ([behaviour/adoption]).
- crumbkit-test: [`Budgets`] and [`PathBudgets`] take a reason with each
  budget, a command's budget is a [`Budget`], and a tool can raise a
  budget above crumbkit's default ([behaviour/help/checks]).
- crumbkit: a [`Document`] component may hold dots and dashes, so a
  domain such as `example.dev` names a document's owner ([behaviour/schemas]).
- crumbkit-test: [`check_document_ids`] takes opt-outs from the document
  name rule, and [`check_schema_goldens`] fails on two ids whose golden
  files share a name ([behaviour/schemas/commands]).
- crumbkit: each row of `schemas list` has a `kind` field and column, which
  is `output`, `unwrapped` or `file` ([behaviour/schemas/commands]).
- crumbkit-test: [`check_document_ids`] fails on a document without
  crumbkit's envelope unless an opt-out of `Rule::Envelope` names its
  command ([behaviour/adoption/opt-outs]).
- crumbkit-test: [`check_schema_goldens`] pins the schemas of file formats
  and fails on a file format with the id of another document ([behaviour/schemas/commands]).
- crumbkit-usage: `findings` and `figures` take the tool's
  `Guide`, which gives the meaning of each exit code ([behaviour/usage-log/report]).
- crumbkit: [`parse`] returns a `Parsed` in place of the `Command`. It
  holds the command and the typed words, and `Output::set_command` takes
  either ([behaviour/adoption]).
- crumbkit: [`Sink`] has a third type parameter for standard input, and
  `Sink::with_input` builds one for tests.
- crumbkit-test: [`check_grammar`] no longer checks `--dry-run`, which
  [`check_effects`] checks.
- crumbkit: `Output::confirm` asks only when no coding agent is detected,
  and otherwise fails as it does without a terminal ([behaviour/effects/pickers]).
- crumbkit: crumbkit enables clap's `error-context` feature, which adds
  about 33 KB to a tool's release binary ([project/dependencies]).
- cargo-crumbkit: the failures of building and running a tool's binary
  have `crumbkit::tool::*` codes, such as `crumbkit::tool::build_failed`,
  which `weigh` and `docs` share ([behaviour/help/weight]).
- crumbkit-aliases: `aliases list` lists the entries with a problem first,
  so a page cut short by `--limit` still shows them ([crumbkit-aliases]).
- crumbkit: the confirmation codes are `crumbkit::confirmation::declined`
  and `crumbkit::confirmation::needs_yes`, whose area is a noun ([behaviour/failures]).
- cargo-crumbkit: the failures of `weigh` have `crumbkit::weight::*` codes,
  such as `crumbkit::weight::help_failed` ([behaviour/help/weight]).

- crumbkit-test: [`check_opt_outs`] takes the tool's guide and lists an
  output budget that the guide sets as `output-budget/run` ([behaviour/output/budget]).
- crumbkit: the JSON Schema of each listing and list document holds the
  optional `cut` object, and the documents keep their `v1` ids
  ([behaviour/output/budget]).
- crumbkit: in text, a listing's footer, empty note and note, the `Next:`
  line, the dry-run line, the cut line and a stream's notes print on
  standard error after standard output is flushed ([behaviour/output/listings]).
- crumbkit-test: [`check_examples`] compares an example's standard error
  with its `.stderr` golden file, and fails on standard error only for a
  `warning: crumbkit ` line ([behaviour/checks/end-to-end]).
- cargo-crumbkit: `weigh` adds the size of an example's `.stderr` golden
  file to the command's output weight ([behaviour/help/weight]).
- crumbkit: every listing's JSON document holds `truncated`, which is true
  when the document leaves out rows because of `--limit` or the output
  budget, and false when it holds every row ([behaviour/schemas]).
- crumbkit-test: [`check_opt_outs`] gives the cost of a
  `documents/envelope` opt-out as a document without `truncated` in place
  of `total`.
- crumbkit: every listing's JSON Schema marks `total` as optional, and the
  documents keep their `v1` ids, because no schema has been released
  ([behaviour/schemas]).
- crumbkit-markdown: the reference refuses a `commands list` document that
  leaves out `total` or holds `"truncated": true`, because it would leave
  commands out.
- crumbkit: with the `miette` feature, a text failure prints one source
  line before and after each label's lines, where the source has them
  ([behaviour/output]).
- crumbkit: with the `miette` feature, a text failure prints every line of
  a span over several lines, with carets on its first and last line, and
  counts the lines left out of a span over more than 7 lines ([behaviour/output]).
- crumbkit: with the `miette` feature, labels on the same or nearby lines
  print their `at:` lines together and share their source lines, and each
  underline ends with its label's text ([behaviour/output]).
- crumbkit: with the `miette` feature, the carets under a label measure
  terminal columns with unicode-width, so they line up after wide
  characters such as CJK text ([behaviour/output]).
- crumbkit-test: [`check_recoveries`] fills a lowercase placeholder such
  as `<path>` from the value of the same name ([behaviour/checks/recovery-chains]).
- crumbkit-test: [`check_recoveries`] fills placeholders and reports
  `recoveries/field-value` from the fields of the failure that a reader
  returns ([behaviour/checks/recovery-chains]).
- crumbkit-test: [`check_recoveries`] follows every failure that a run
  prints, such as each entry of a batch, and a start passes when any of
  its failures carries its code ([behaviour/checks/recovery-chains]).
- crumbkit-test: [`check_recoveries`] compares a step's code with the code
  of every earlier failure of its chain, so a chain that returns to an
  earlier code through another code fails the check ([behaviour/checks/recovery-chains]).
- crumbkit-test: [`check_recoveries`] reads a failed run's last `code:`
  line when the run prints no failure document ([behaviour/failures/excerpts-and-readers]).
- crumbkit-test: [`check_twins`] adds `--json` to both lines of each twin
  when neither line holds it, as [`check_recoveries`] does, so a tool's
  reader sees the failure an agent reads ([behaviour/checks/end-to-end]).
- crumbkit-test: [`check_twin`] refuses a twin whose admitted line adds a
  help or version word, or runs another command than the refused line
  ([behaviour/checks/end-to-end]).
- crumbkit-test: a check's run whose tool exits while a process it started
  keeps standard output or standard error open ends with a problem at the
  run's timeout, and the check no longer waits for that process ([behaviour/checks/end-to-end]).
- crumbkit-test: [`check_twin`] and [`check_twins`] take the tool's command
  tree first and read each line's command from it, so a global option
  before the path and an alias name the same command ([behaviour/checks/end-to-end]).
- crumbkit-test: [`check_twin`] refuses a twin in which neither line runs a
  command, so a twin of the misspelt `books lst` admits `books list` and
  not `books` ([behaviour/checks/end-to-end]).
- crumbkit: an `Exit` may list one of crumbkit's failure codes or the
  tool's rename of it, so a refused command line can exit with the tool's
  code ([behaviour/adoption/declarations]).
- crumbkit: `help exit-codes` and the `commands list` note leave out
  crumbkit's 2 when a refusal exits with another code ([behaviour/failures/exit-codes]).
- crumbkit-usage: `self usage` and `self figures list` count a run as refused
  when it exited with the code that the guide gives a refused command line
  ([behaviour/usage-log/report]).
- crumbkit-test: [`check_exit_codes`] accepts an exit that lists one of
  crumbkit's codes, and refuses the exit code 1 or 2 without an opt-out of
  `Rule::SharedExit`. [`check_twin`], [`check_recoveries`] and
  [`check_output_budget`] expect the codes and exits that the guide
  declares ([behaviour/adoption/declarations]).
- crumbkit: [`finish`] and [`stream`] exit with 1 when a row reports a
  problem and the run has no failure, and the text ends with a note that
  counts those rows ([behaviour/output/listings]).
- crumbkit: `help exit-codes` says that 1 also means a row of the result
  reported a problem ([behaviour/output/listings]).
- crumbkit-aliases: `aliases list` exits with 1 while an entry of the
  aliases file has a problem ([behaviour/parsing/aliases]).
- crumbkit: a leaf's help leaves out each view flag that its document
  cannot use, and [`parse`] refuses such a flag as a refused command line
  before the handler runs ([behaviour/output]).
- crumbkit: [`finish`] and [`stream`] refuse `--long` without `--json`
  for prose, and `--long` for enveloped rows without long columns that do
  not print whole ([behaviour/output]).
- crumbkit: `complete_to` takes the name of the completion variable, which
  the registration script sets ([behaviour/parsing/completion]).
- crumbkit: `Batch::new` takes the command, the argument and the keys
  that the caller gave, and the handler pushes one result for each key, so
  each failed key has its own failure ([behaviour/output]).
- crumbkit: a batch past the output budget ends with a failure whose
  `left_out` lists the keys it left out in input order, and whose recovery
  runs the command once with those keys. `unlisted` counts the rest
  ([behaviour/output/budget]).
- crumbkit: a batch whose handler stopped before its last key ends with the
  over-budget failure that lists the keys it never fetched, even when its
  rows fit ([behaviour/output/budget]).
- crumbkit: [`complete`], [`complete_with`], [`complete_with_words`],
  `complete_to` and [`command_path`] take the tool's guide, so they read its
  `Guide::dashed_forms` declaration as [`parse`] does ([behaviour/adoption]).
- crumbkit-test: [`check_grammar`] takes the tool's guide, and with
  `Guide::dashed_forms` it accepts a resource or verb named in another style
  that answers to its dashed form without an opt-out of
  `Rule::ResourceName` ([behaviour/adoption]).
- crumbkit-test: [`check_opt_outs`] lists the `Guide::dashed_forms`
  declaration and each command that answers to its dashed form as
  customisations ([behaviour/adoption/declarations]).
- crumbkit: [`ReadFailure`] holds each field as a `FieldValue`, so a
  [`FailureReader`] gives back a null, list or object field as the failure
  held it ([behaviour/failures/excerpts-and-readers]).
- crumbkit: [`help::RuntimeLeaf`] no longer implements `PartialEq` and
  `Eq`, because it holds the function of its refusal alternatives.
- crumbkit-test: `RuntimeFailing::at` returns a `RuntimePlace`, which has
  no code or words and no method that turns it into a `Failing`, so a place
  used as a command line is a compile error ([behaviour/adoption]).
- crumbkit-test: the failure reader leaves out a field of crumbkit's
  failure document that holds a fraction, which it read as text before.
- crumbkit: `Guide::printed` and `Guide::failure_exit` take the command
  path of the run, because a leaf's renames apply to its own command
  ([behaviour/adoption/declarations]).
- crumbkit: the schema of [`Bytes`] is one object with `text` and
  `base64` and a `oneOf` that requires one of them, so a flattened `Bytes`
  field lists both among the row's properties ([behaviour/schemas]).
- crumbkit-test: [`check_output_budget`] accepts a run that prints past
  the budget only when its document always prints its first answer, and
  accepts exit code 0 past the budget only for one such answer
  ([behaviour/output/budget]).
- crumbkit: [`finish`] fails to compile for a row, a `Vec` or a `Listing`,
  and [`stream`] for a row type, whose [`Row`]`::COLUMNS` is empty, because
  such rows printed none of their fields ([behaviour/output]).
- crumbkit: [`finish_to`] returns the exit code as a `u8`, so a tool can
  record the code before it exits ([behaviour/output]).
- crumbkit: the one over-budget failure of a batch names every key left out
  when the first row and a failure that names no key already pass the budget
  ([behaviour/output/budget]).
- crumbkit: [`events::observe`] installs up to four observers, and each
  report reaches every installed observer in install order. A tool's own
  observer and the usage log both hear each run ([behaviour/run-observer]).
- crumbkit-usage: `start` after a tool installed its own observer records
  the run, and a second `start` installs the log's observer no second time
  ([behaviour/usage-log]).
- crumbkit-test: [`check_names`] and [`check_grammar`] take [`Pages`] in
  place of a guide. A tool that parses with clap alone passes
  `Pages::clap()`, and a guided tool passes `Pages::rendered` or
  `Pages::binary` with its guide ([behaviour/checks]).
- crumbkit-test: [`check_grammar`] skips hidden commands, as help does, so
  a hidden leaf such as `__query` needs no verb. A grammar opt-out naming a
  hidden command now fails as stale; remove it. A hidden `help` still fails
  ([behaviour/checks]).
- crumbkit-test: the first line of the opt-out report counts budgets apart
  from opt-outs, such as `shelf has 3 opt-outs from the conventions and sets
  1 budget.` ([behaviour/adoption/opt-outs]).
- crumbkit-test: [`check_exit_codes`] passes a single exit code from 129
  to 159, which a run that a signal ended returns, without an opt-out. An
  opt-out of `exit-codes/shell-code` for such a code now fails as stale;
  remove it ([behaviour/failures/exit-codes]).
- crumbkit-test: [`check_guide`] takes the tool's opt-outs as a third
  argument. A tool without opt-outs passes `&[]`
  ([behaviour/help/examples]).
- crumbkit-test: [`check_guide`]'s document rule applies only to a leaf
  whose command takes a global `--json`, `--fields`, `--long` or `--full`.
  A `guide/document` opt-out for any other leaf now fails as stale; remove
  it ([behaviour/output]).
- crumbkit: the refusal of a command line that stops at a group names the
  group's visible subcommands, so `shelf books` prints `needs a subcommand:
  list, show, summarize, remove` ([behaviour/failures]).
- crumbkit: the refusal of a command line that leaves out a required
  argument with possible values lists them after the argument, as in
  `<SHELL> [possible values: bash, fish, zsh]`, as an invalid value does
  ([behaviour/failures]).
- crumbkit: in text, a command line that stops at a group prints the
  group's `-h` page, and a refusal from clap prints clap's usage as
  `usage:` lines under `error:`. The failure document is unchanged
  ([behaviour/failures]).
- crumbkit: the text table that `finish` prints leaves out a column whose
  field is null or missing in every shown row. A column that `--fields`
  names still prints, and `--json` and a stream's text are unchanged
  ([behaviour/output]).
- crumbkit: a text table at a terminal narrows its widest columns to fit
  the terminal's width and ends each cut cell with `…`. `Row::UNCUT_COLUMNS`
  names the columns that it never cuts ([behaviour/output/terminal]).
- crumbkit: a refusal on standard error stays plain at a terminal whose
  `TERM` is `dumb` and under `CLICOLOR=0`, as help does, unless
  `CLICOLOR_FORCE` forces colour ([behaviour/parsing]).
- crumbkit: an [`Age`] of seven days or more prints in whole weeks, such
  as `1w` for 13 days and `2w` for 14 days, in text and in its `Display`.
  JSON keeps the RFC 3339 time ([behaviour/output]).
- crumbkit: a listing whose summary's `Display` writes no text prints no
  summary line in text, so the header is the first line. The JSON document
  still holds the summary ([behaviour/output/listings]).
- crumbkit: the help of `--json`, `--fields`, `--long` and `--full` says
  what prints without the flag, such as `The default prints text.`
  ([behaviour/output]).

### Removed

- crumbkit-core: the crate is gone. crumbkit holds every type it held, each
  at the path at which crumbkit re-exported it, so a tool built on crumbkit
  changes nothing ([behaviour/adoption]).
- crumbkit: `Output::set_command`, `Parsed` and `Parsed::guided` are gone,
  and [`Output`] no longer derives `clap::Args` or `Default`, because every
  `Output` that a tool gets already holds the command ([behaviour/parsing]).
- crumbkit: the codes `crumbkit::commands::unavailable` and
  `crumbkit::schemas::unavailable` are gone, because every `Output` holds a
  command.
- crumbkit-aliases: the code `crumbkit::aliases::unavailable` is gone,
  because every `Output` holds a command ([crumbkit-aliases]).
- crumbkit: `events::observer` is gone, because a process can hold several
  observers ([behaviour/run-observer]).
- crumbkit-test: `Rule::DocumentName` is gone. A document named other than
  its command's path is a declaration, which [`check_document_ids`]
  accepts and [`check_opt_outs`] lists as a `document-name` customisation
  ([behaviour/adoption/declarations]).
- crumbkit: `help::split` is gone. [`check_recoveries`] reads a recovery's
  words with its own private reading, which also reads double-quoted words
  and refuses a `$` or a backtick between double quotes ([behaviour/checks/recovery-chains]).
- crumbkit: `Document::over_budget` and `Document::over_budget_code`
  are gone, because a rename of `crumbkit::output::over_budget` in
  `Guide::codes` sets the code for every document ([behaviour/output/budget]).
- crumbkit: `Call::word` is gone, because `Call::value` adds a runtime value
  and checks it against the tool's command tree ([`Call`]).
- crumbkit-child: `child::hand_over_json`, `Json` and the codes
  `crumbkit::child::no_json`, `crumbkit::child::bad_json` and
  `crumbkit::child::failed` are gone. [`child::hand_over`] refuses `--json`
  with `<tool>::cli::usage`, and a tool reads a child's JSON itself
  ([behaviour/output/child-processes]).
- crumbkit-usage: `start_with`, `Signals` and `section` are gone, with the
  record's `ext` field. `start` writes the line when SIGINT or SIGTERM ends
  the run, and a tool that handles either signal itself runs without the
  log ([`usage`], [behaviour/usage-log]).
- crumbkit-picker: the crate is gone, and its `Menu` is [`pick::Menu`] in
  crumbkit, so a tool with a picker depends on crumbkit alone
  ([behaviour/effects/pickers]).
- crumbkit: the topic list that `<tool> help` printed is gone, with its
  `Next: <tool> help <TOPIC>` line. crumbkit prints a topic's summary
  nowhere ([behaviour/help]).

### Fixed

- crumbkit: the compact schema of an enum row gives a variant without a
  column or the children field a property that admits null, so the
  compact document matches even when the variant refuses unknown fields
  ([behaviour/schemas]).
- crumbkit: a refusal's `-h` recovery names the deepest typed command that
  has a help flag, and offers no step when no command on the path has one.
  Before, it could name a `-h` call that clap refuses ([behaviour/failures]).
- crumbkit: a refusal prints as a JSON document, and `Output::is_json` of
  its [`Stop`] is true, only when a command on the typed path declares
  `--json`. An undeclared `--json` counted before ([behaviour/parsing]).
- crumbkit: a `help` command line that ends with flags, such as
  `<tool> help --json`, prints the help of the command it names, as
  `<tool> --help --json` does. A root or group without the flag refused
  the line before ([behaviour/help]).
- crumbkit: `<tool> help <TOPIC> --name value` prints the topic, because
  crumbkit reads the words after `help` with the root's options, so an
  option's separate value names no topic. The line was refused before
  ([behaviour/help]).
- crumbkit: a [`Listing`] from `Listing::uncounted` or [`Page::uncounted`]
  never states a total in JSON or text, even when it holds every row or the
  output budget cut it ([behaviour/output/listings]).
- crumbkit: a batch's one over-budget failure names the first later answer
  that does not fit, every answer after it and every unfetched key, in text
  and JSON alike. A budget of 1 reads `1 byte` ([behaviour/output/budget]).
- crumbkit: when the handler returns a failure, [`finish`] refuses only
  conflicting view flags and otherwise prints the failure. [`parse`] refuses
  an unknown `--fields` name before the handler runs on a leaf with a
  document ([behaviour/output]).
- crumbkit: the over-budget recovery of a batch, and each per-key recovery,
  reruns the caller's words with the keys left out, keeping `--json`,
  `--fields`, filters and global options ([behaviour/output/budget]).
- crumbkit: a [`Listing`] that `Listing::from_all` or [`Page`]'s
  `first_of` cut to its limit counts the rows that report a problem among
  every row, so the exit and the note include the cut rows
  ([behaviour/output/listings]).
- crumbkit: the `Output` inside a [`Stop`] uses the guide's output budget
  in place of crumbkit's default.
- crumbkit: a debug build of a tool whose `main` never calls
  `Output::set_command` writes a warning from `finish` and `stream`, and
  crumbkit-test's `check_examples` and `check_recoveries` fail on it
  ([behaviour/adoption]).
- crumbkit: `--full` without `--json`, and `--fields` with `--long` or
  `--full`, are refused in crumbkit's words with a hint that names the flag
  to add or drop, in place of clap's error ([behaviour/output]).
- crumbkit: a command without a doc comment that flattens `Output`,
  `Page`, `NoInput`, `DryRun`, `Yes` or `Expect`, or takes one of
  crumbkit's argument types, shows no description instead of crumbkit's
  rustdoc ([behaviour/adoption]).
- crumbkit-test: [`check_twins`] requires no twin for a declared code that
  the guide's `Rename` prints in place of one of crumbkit's codes, as its
  docs said ([behaviour/checks/end-to-end]).
- crumbkit: [`parse`] keeps a command's own `after_help` and
  `after_long_help`, and prints a leaf's examples once.
- crumbkit: `commands list <PATH>` lists the global arguments of the
  commands above the branch ([`commands`]).
- crumbkit-test: [`check_help_goldens`] fails on two pages whose golden
  files have one name.
- crumbkit-test: [`check_guide`] reports a goal that names one subcommand
  twice.
- crumbkit-test: [`check_guide`] and [`check_examples`] quote an example's
  words as help prints them.
- crumbkit-test: [`check_examples`] reports failed runs, and a binary that
  cannot start, under their own heading.
- crumbkit-test: [`check_help_sizes`] reports a page that fails to render as
  one problem ([behaviour/help/checks]).
- crumbkit: the `-h` of a headed leaf whose row type names no column
  ends with the `Next:` line that points at the JSON fields that
  `--help` lists ([behaviour/help/examples]).
- crumbkit-test: [`check_examples`], [`check_twin`] and [`check_recoveries`]
  report each run that their timeout stopped as stopped, where a stop up to
  1 ms early showed as a failed run that ended with SIGKILL ([behaviour/checks/end-to-end]).
- crumbkit-test: [`check_output_budget`], [`check_command_reference`] and
  the help checks that run the binary say when their timeout stopped a run,
  and a run without input reads an empty, closed standard input.
- crumbkit-test: the checks that run the binary write standard input on
  their own thread, so a run that never reads an
  input larger than a pipe holds is stopped at its timeout instead of
  blocking the check ([behaviour/checks/end-to-end]).
- crumbkit-usage: a trim of the usage log keeps the newest whole lines within a
  size budget, drops a torn line, and replaces the log in one step under a
  separate lock file ([`usage`], [behaviour/usage-log]).
- crumbkit-usage: a usage-log key file goes into place only when complete, and a
  key of the wrong length is replaced ([behaviour/usage-log]).
- crumbkit-usage: a signal or the end of `main` during the usage log's write
  waits a bounded time for the line to finish ([behaviour/usage-log]).
- crumbkit: `--fields` and a leaf's columns accept the fields of each
  variant of an enum row type ([`Row`]).
- crumbkit: [`parse`] skips each option's values when it walks the typed
  words, so a value never names a subcommand.
- crumbkit: [`parse`] treats a subcommand's global flags as it treats the
  root's on `-h` and the `Global flags:` line.
- crumbkit: when a lookup of [`fetch_each`] panics, the other workers stop
  before they take another id.
- crumbkit-aliases: `aliases list` says that an entry named `help` loses to
  the tool's own help ([crumbkit-aliases]).
- crumbkit-child: a tool that starts the usage log with `Signals::Tool` keeps
  handling Ctrl-C itself after [`child::hand_over`] has run a child
  ([behaviour/output/child-processes]).
- crumbkit-child: on Unix, a Ctrl-C sent while [`child::hand_over`] runs a child
  no longer ends a tool with more than one thread, such as one with the
  usage log, when the signal reaches the tool after the child has exited
  ([behaviour/output/child-processes]).
- crumbkit: a refusal from [`parse`] names the real flag or subcommand
  where clap suggests a hidden alias, and names it once.
- crumbkit: a refusal from [`parse`] leaves out each command or flag that
  clap suggests and the tool hid, and leaves out clap's tip when nothing
  else remains.
- crumbkit-usage: the usage log's `nearest` records the real flag when clap
  suggests a hidden alias, and records nothing when clap suggests a hidden
  flag ([`usage`]).
- crumbkit-test: [`check_names`] skips hidden commands, everything below
  them and hidden arguments, because no help page shows them.
- crumbkit: a refusal from [`parse`] prints as JSON only when the walk reads
  `--json` as a flag, so an option's value of `--json` no longer counts
  ([behaviour/help]).
- crumbkit-test: [`check_recoveries`] adds `--json` before a `--` word, so
  the tool reads it as a flag and not as a positional value ([behaviour/checks/recovery-chains]).
- crumbkit-test: a check kills a run whose exit it cannot learn before it
  reports the error, so the run does not outlive the check ([behaviour/checks/end-to-end]).
- crumbkit-test: [`check_examples`] and the other checks that run a tool's
  binary create each run's XDG directories below the canonical temporary
  directory, so their paths hold no symbolic link
  ([behaviour/checks/end-to-end]).
- crumbkit: a refusal from [`parse`] separates several missing required
  arguments with commas, as in `--edit <APP>, <NAME>`, so they no longer
  read as one option that takes two values ([behaviour/failures]).
- crumbkit: `Refused::flags`, `Stop::flags` and their `value` getters read
  the words that the caller typed, so `<tool> help nosuch` reports no
  flags. The word `help` reported a `help` flag before
  ([behaviour/parsing]).

[Unreleased]: https://github.com/crumbkit/crumbkit/compare/v0.3.0...HEAD
[0.3.0]: https://github.com/crumbkit/crumbkit/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/crumbkit/crumbkit/compare/v0.1.0...v0.2.0
[0.1.1]: https://github.com/crumbkit/crumbkit/compare/v0.1.0...a85fa49c767a4313bbfa3261b84c4f6b4cbc73c1
[0.1.0]: https://github.com/crumbkit/crumbkit/releases/tag/v0.1.0

<!-- Each label below points at the source file that holds the item's
rustdoc, or at the page in docs/ that describes the behaviour. -->

[`Row`]: crates/crumbkit/src/row.rs
[`Style`]: crates/crumbkit/src/style.rs
[`Document`]: crates/crumbkit/src/document.rs
[`Output`]: crates/crumbkit/src/output.rs
[`Output::new`]: crates/crumbkit/src/output/build.rs
[`finish`]: crates/crumbkit/src/output.rs
[`finish_to`]: crates/crumbkit/src/output.rs
[`stream`]: crates/crumbkit/src/output/stream.rs
[`Stream`]: crates/crumbkit/src/stream.rs
[`Streaming`]: crates/crumbkit/src/output/stream.rs
[`Page`]: crates/crumbkit/src/page.rs
[`Listing::uncounted`]: crates/crumbkit/src/listing.rs
[`Page::uncounted`]: crates/crumbkit/src/page.rs
[`Listing`]: crates/crumbkit/src/listing.rs
[`Step`]: crates/crumbkit/src/step.rs
[`Program`]: crates/crumbkit/src/step.rs
[`Call`]: crates/crumbkit/src/call.rs
[`Failure`]: crates/crumbkit/src/failure.rs
[`Recovery`]: crates/crumbkit/src/failure.rs
[`Code`]: crates/crumbkit/src/code.rs
[`Spelling`]: crates/crumbkit/src/code.rs
[`Code::runtime`]: crates/crumbkit/src/code/runtime.rs
[`Error`]: crates/crumbkit/src/failure.rs
[`Batch`]: crates/crumbkit/src/batch.rs
[`Prose`]: crates/crumbkit/src/prose.rs
[`Bytes`]: crates/crumbkit/src/bytes.rs
[`Age`]: crates/crumbkit/src/age.rs
[`Shown`]: crates/crumbkit/src/shown.rs
[`Duration`]: crates/crumbkit/src/elapsed.rs
[`fetch_each`]: crates/crumbkit/src/fetch.rs
[`report`]: crates/crumbkit/src/report.rs
[`parse`]: crates/crumbkit/src/parse.rs
[`command_path`]: crates/crumbkit/src/parse/walk.rs
[`dashed_form`]: https://github.com/crumbkit/crumbkit/blob/db7f1f076e1483c2916847e8af36ad0ec79c30ee/crates/crumbkit/src/dashed.rs
[`is_dashed`]: https://github.com/crumbkit/crumbkit/blob/db7f1f076e1483c2916847e8af36ad0ec79c30ee/crates/crumbkit/src/dashed.rs
[`RuntimeFailing`]: crates/crumbkit-test/src/recoveries/runtime.rs
[`Stop`]: crates/crumbkit/src/parse/stop.rs
[`try_parse`]: crates/crumbkit/src/parse.rs
[`Refused`]: crates/crumbkit/src/parse/refused.rs
[`Printed`]: crates/crumbkit/src/parse/stop.rs
[`events::ended`]: crates/crumbkit/src/events.rs
[`events::tolerated`]: crates/crumbkit/src/events.rs
[`events`]: crates/crumbkit/src/events.rs
[`events::observe`]: crates/crumbkit/src/events.rs
[`help`]: crates/crumbkit/src/help.rs
[`help::quote`]: crates/crumbkit/src/help.rs
[`help::ViewFlag`]: crates/crumbkit/src/help/view.rs
[`help::RuntimeLeaf`]: crates/crumbkit/src/help/runtime.rs
[`help::Group`]: crates/crumbkit/src/help/group.rs
[`help::FileFormat`]: crates/crumbkit/src/help/format.rs
[`commands`]: crates/crumbkit/src/commands.rs
[`schemas`]: crates/crumbkit/src/schemas.rs
[`usage`]: crates/crumbkit-usage/src/lib.rs
[`trace`]: crates/crumbkit/src/trace.rs
[`trace::child_env`]: crates/crumbkit/src/trace.rs
[schemas]: crates/crumbkit/schemas
[`check_codes`]: crates/crumbkit-test/src/codes.rs
[`check_names`]: crates/crumbkit-test/src/names.rs
[`check_grammar`]: crates/crumbkit-test/src/grammar.rs
[`check_listings`]: crates/crumbkit-test/src/listings.rs
[`check_filters`]: crates/crumbkit-test/src/filters.rs
[`check_guide`]: crates/crumbkit-test/src/guide.rs
[`check_exit_codes`]: crates/crumbkit-test/src/exits.rs
[`help::Exit`]: crates/crumbkit/src/help/exit.rs
[`help::Rename`]: https://github.com/crumbkit/crumbkit/blob/db7f1f076e1483c2916847e8af36ad0ec79c30ee/crates/crumbkit/src/help/rename.rs
[`check_help_sizes`]: crates/crumbkit-test/src/sizes.rs
[`check_help_goldens`]: crates/crumbkit-test/src/goldens.rs
[`check_examples`]: crates/crumbkit-test/src/examples.rs
[`Examples`]: crates/crumbkit-test/src/examples/settings.rs
[`FailureReader`]: crates/crumbkit-test/src/failures.rs
[crumbkit-aliases]: crates/crumbkit-aliases/README.md
[crumbkit-skills]: crates/crumbkit-skills/README.md
[crumbkit-usage]: crates/crumbkit-usage/README.md
[crumbkit-child]: crates/crumbkit-child/README.md
[crumbkit-derive]: crates/crumbkit-derive/README.md
[`Error::unclassified`]: crates/crumbkit/src/unclassified.rs
[`RenderCall`]: crates/crumbkit/src/call.rs
[cargo-crumbkit]: crates/cargo-crumbkit/README.md
[`example_golden_name`]: crates/crumbkit-test/src/examples.rs
[`check_schema_goldens`]: crates/crumbkit-test/src/schemas.rs
[`check_document_ids`]: crates/crumbkit-test/src/documents.rs
[`check_mounts`]: crates/crumbkit-test/src/documents.rs
[`check_path_weights`]: crates/crumbkit-test/src/weights.rs
[`Allow`]: crates/crumbkit-test/src/allow.rs
[`Allow::untwinned`]: crates/crumbkit-test/src/allow.rs
[`Failing::env`]: crates/crumbkit-test/src/recoveries.rs
[`Twin::variable`]: crates/crumbkit-test/src/twins/coverage.rs
[`check_opt_outs`]: crates/crumbkit-test/src/opt_outs.rs
[`check_output_budget`]: crates/crumbkit-test/src/output_budget.rs
[`Budget`]: crates/crumbkit-test/src/budget.rs
[`Budgets`]: crates/crumbkit-test/src/sizes.rs
[`Pages`]: crates/crumbkit-test/src/pages.rs
[`PathBudgets`]: crates/crumbkit-test/src/weights.rs
[`Effects`]: crates/crumbkit/src/help/effects.rs
[`DryRun`]: crates/crumbkit/src/output/dry_run.rs
[`Yes`]: crates/crumbkit/src/output/confirm.rs
[`ViewFlags`]: crates/crumbkit/src/output/build.rs
[`Sink`]: crates/crumbkit/src/sink.rs
[`check_effects`]: crates/crumbkit-test/src/effects.rs
[`child::hand_over`]: crates/crumbkit-child/src/hand_over.rs
[`child::hand_over_json`]: crates/crumbkit-child/src/hand_over.rs
[`Picker`]: crates/crumbkit/src/pick.rs
[`NoInput`]: crates/crumbkit/src/pick/no_input.rs
[`pick::Menu`]: crates/crumbkit/src/pick/menu.rs
[crumbkit-markdown]: crates/crumbkit-markdown/README.md
[`check_command_reference`]: crates/crumbkit-test/src/reference.rs
[`ReadFailure`]: crates/crumbkit-test/src/failures.rs
[`codes`]: crates/crumbkit/src/codes.rs
[`check_recoveries`]: crates/crumbkit-test/src/recoveries.rs
[`check_twin`]: crates/crumbkit-test/src/twins.rs
[`check_twins`]: crates/crumbkit-test/src/twins/coverage.rs
[`complete`]: crates/crumbkit/src/complete.rs
[`complete_with`]: crates/crumbkit/src/complete.rs
[`complete_with_words`]: crates/crumbkit/src/complete.rs
[`complete_to`]: crates/crumbkit/src/complete.rs
[`Expect`]: crates/crumbkit/src/expect.rs
[`run`]: crates/crumbkit-process/src/run.rs
[`Escalation`]: crates/crumbkit-process/src/escalation.rs
[`Cancel`]: crates/crumbkit-process/src/cancel.rs
[`line_queue`]: crates/crumbkit-process/src/lines.rs
[`start_under`]: crates/crumbkit-usage/src/recorder.rs
[behaviour/adoption]: docs/behaviour/adoption/README.md
[behaviour/adoption/declarations]: docs/behaviour/adoption/declarations.md
[behaviour/adoption/opt-outs]: docs/behaviour/adoption/opt-outs.md
[behaviour/checks]: docs/behaviour/checks/README.md
[behaviour/clock]: docs/behaviour/clock/README.md
[`Suite`]: crates/crumbkit-test/src/suite.rs
[behaviour/checks/golden-files]: docs/behaviour/checks/golden-files.md
[behaviour/checks/end-to-end]: docs/behaviour/checks/end-to-end.md
[behaviour/checks/recovery-chains]: docs/behaviour/checks/recovery-chains/README.md
[behaviour/durable-files]: docs/behaviour/durable-files.md
[behaviour/reading]: docs/behaviour/reading/README.md
[behaviour/text-types]: docs/behaviour/text-types/README.md
[behaviour/effects]: docs/behaviour/effects/README.md
[behaviour/interrupts]: docs/behaviour/interrupts/README.md
[behaviour/effects/pickers]: docs/behaviour/effects/pickers.md
[behaviour/effects/write-guards]: docs/behaviour/effects/write-guards.md
[behaviour/failures]: docs/behaviour/failures/README.md
[behaviour/output/styles]: docs/behaviour/output/styles/README.md
[behaviour/failures/recoveries]: docs/behaviour/failures/recoveries/README.md
[behaviour/failures/derive]: docs/behaviour/failures/derive.md
[behaviour/failures/exit-codes]: docs/behaviour/failures/exit-codes.md
[behaviour/failures/excerpts-and-readers]: docs/behaviour/failures/excerpts-and-readers.md
[behaviour/help]: docs/behaviour/help/README.md
[behaviour/help/built-in]: docs/behaviour/help/built-in/README.md
[behaviour/help/checks]: docs/behaviour/help/checks.md
[behaviour/help/leaves]: docs/behaviour/help/leaves/README.md
[behaviour/help/commands-list]: docs/behaviour/help/commands-list.md
[behaviour/help/examples]: docs/behaviour/help/examples.md
[behaviour/help/guides]: docs/behaviour/help/guides/README.md
[behaviour/help/headings]: docs/behaviour/help/headings/README.md
[behaviour/help/reference]: docs/behaviour/help/reference.md
[behaviour/help/skill-check]: docs/behaviour/help/skill-check/README.md
[behaviour/help/skill-draft]: docs/behaviour/help/skill-draft/README.md
[behaviour/help/skill-guides]: docs/behaviour/help/skill-guides/README.md
[behaviour/help/weight]: docs/behaviour/help/weight.md
[behaviour/output]: docs/behaviour/output/README.md
[behaviour/output/values]: docs/behaviour/output/values/README.md
[behaviour/output/cells]: docs/behaviour/output/cells/README.md
[behaviour/output/budget]: docs/behaviour/output/budget/README.md
[behaviour/output/child-processes]: docs/behaviour/output/child-processes.md
[behaviour/output/json-layout]: docs/behaviour/output/json-layout.md
[behaviour/output/listings]: docs/behaviour/output/listings/README.md
[behaviour/output/shapes]: docs/behaviour/output/shapes/README.md
[behaviour/output/streams]: docs/behaviour/output/streams.md
[behaviour/output/text-columns]: docs/behaviour/output/text-columns/README.md
[behaviour/output/terminal]: docs/behaviour/output/terminal.md
[behaviour/parsing]: docs/behaviour/parsing/README.md
[behaviour/parsing/aliases]: docs/behaviour/parsing/aliases.md
[behaviour/parsing/completion]: docs/behaviour/parsing/completion.md
[behaviour/process-runs]: docs/behaviour/process-runs/README.md
[behaviour/processes]: docs/behaviour/processes.md
[behaviour/run-observer]: docs/behaviour/run-observer/README.md
[behaviour/schemas]: docs/behaviour/schemas/README.md
[behaviour/schemas/commands]: docs/behaviour/schemas/commands.md
[behaviour/usage-log]: docs/behaviour/usage-log/README.md
[behaviour/usage-log/export]: docs/behaviour/usage-log/export/README.md
[behaviour/usage-log/program]: docs/behaviour/usage-log/program/README.md
[behaviour/usage-log/report]: docs/behaviour/usage-log/report.md
[behaviour/usage-log/trace-context]: docs/behaviour/usage-log/trace-context.md
[project/dependencies]: docs/project/dependencies/README.md
[project/testing]: docs/project/testing.md
[standards/adoption]: docs/standards/adoption.md
