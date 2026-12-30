# Commands of `cargo`

This reference is generated from the help of `cargo`. Edit the help in the tool's code, and not this file.

## `cargo`

Cargo subcommands for tools built with crumbkit

### Commands

- [`cargo crumbkit`](#cargo-crumbkit): Measure and explore tools built with crumbkit

### Arguments

- `--json`: Print the result as a JSON document. The default prints text. Works after every subcommand.
- `--fields <FIELD>`: Print only these comma-separated fields, in this order. The default prints the compact columns. Takes more than one value. Works after every subcommand.
- `--long`: Add the long columns after the compact ones. The default prints only the compact columns. Works after every subcommand.
- `--full`: With --json, print every field of every row. The default prints only the fields of the columns. Works after every subcommand.
- `--no-input`: Fail instead of asking a question. Works after every subcommand.

## `cargo crumbkit`

Measure and explore tools built with crumbkit

### Commands

- [`cargo crumbkit weigh`](#cargo-crumbkit-weigh): Measure the bytes that an agent reads on each path through a tool's help
- [`cargo crumbkit docs`](#cargo-crumbkit-docs): Write a Markdown reference of every command of a tool to a file
- [`cargo crumbkit tool-skill`](#cargo-crumbkit-tool-skill): Draft and check a tool's agent skill
- [`cargo crumbkit skills`](#cargo-crumbkit-skills): Install cargo crumbkit's own skill
- [`cargo crumbkit commands`](#cargo-crumbkit-commands): Explore cargo crumbkit's commands
- [`cargo crumbkit schemas`](#cargo-crumbkit-schemas): Explore cargo crumbkit's JSON documents

## `cargo crumbkit weigh`

Measure the bytes that an agent reads on each path through a tool's help

### Arguments

- `--bin <NAME>`: Build this binary of the current workspace and weigh its help. Required.
- `--goldens <DIR>`: Read the examples' golden files from this directory \[default: tests/golden/examples in the binary's package\]
- `--usage`: Add the runs, help pages and output of each command from the tool's usage log
- `--log <FILE>`: Read the usage figures from this log instead of the tool's own; implies --usage
- `--since <DURATION>`: How far back to read the usage log, such as 12h, 7d or 2w \[default: 7d\]

### Examples

Weigh each path through shelf's help.

```sh
cargo crumbkit weigh --bin shelf
```

Print the weights as JSON.

```sh
cargo crumbkit weigh --bin shelf --json
```

Add the figures of shelf's own usage log.

```sh
cargo crumbkit weigh --bin shelf --usage
```

### Columns

- `path`: The command line that runs the command, such as `shelf books list`.
- `short_help`: The bytes of the command's `-h` page.
- `output`: The bytes of the largest golden file of the command's examples, or null when no example has a golden file.
- `path_total`: The bytes that an agent reads to find and run the command: each `-h` page from the root down to the command, and the command's output.
- `runs`: With --usage, the runs of the command in the usage log that printed no help page, and null without it.
- `help_before`: With --usage, the help pages that each run's session read since its previous run that printed no help page, summed over the command's runs, and null without it.
- `p95_output`: With --usage, the 95th percentile of the bytes that the command's runs wrote to standard output, and null without it or when no run printed a result.

### Columns that `--long` adds

- `long_help`: The bytes of the command's `--help` page.

Effects: additive, idempotent, open-world, runs a program the caller names.

## `cargo crumbkit docs`

Write a Markdown reference of every command of a tool to a file

### Arguments

- `--bin <NAME>`: Build this binary of the current workspace and describe its commands. Required.
- `--out <FILE>`: Write the reference to this file \[default: docs/commands.md in the binary's package\]

### Examples

Write shelf's reference to its docs/commands.md.

```sh
cargo crumbkit docs --bin shelf
```

Effects: destructive, idempotent, open-world, runs a program the caller names.

Writes: replaces existing data, without a version check.

## `cargo crumbkit tool-skill`

Draft and check a tool's agent skill

### Commands

- [`cargo crumbkit tool-skill check`](#cargo-crumbkit-tool-skill-check): Check that every command line in a tool's skill names its real commands and flags
- [`cargo crumbkit tool-skill draft`](#cargo-crumbkit-tool-skill-draft): Write the generated sections of a tool's SKILL.md from its commands and exported usage

## `cargo crumbkit tool-skill check`

Check that every command line in a tool's skill names its real commands and flags

### Arguments

- `--bin <NAME>`: Build this binary of the current workspace and check its skill against its commands. Required, or give `--installed` in its place.
- `--installed <NAME>`: Read the commands of this installed tool on PATH instead of building one. Required, or give `--bin` in its place. Takes more than one value.
- `--skill <PATH>`: Check this Markdown file or folder \[default: skill in the binary's package\]
- `--short-form <DISPATCHER>`: Read `<root> <group> <name>` as `<DISPATCHER> <group>.<name>`, such as `board call`. Takes more than one value.
- `--skip-group <GROUP>`: Skip and count the lines of this dispatcher's group, such as `board call lint`. Takes more than one value.

### Examples

Check every shelf command line in a skill file.

```sh
cargo crumbkit tool-skill check --bin shelf --skill tests/fixtures/shelf-skill.md
```

### Columns

- `file`: The path of the skill file.
- `line`: The line of the skill file that holds the command line, counted from 1.
- `span`: The command line as the skill file writes it.
- `reason`: Why the command line does not match the tool's commands, or null when it matches.

Effects: additive, idempotent, open-world, runs a program the caller names.

Text: one line per row, `<FILE>:<LINE>: <SPAN>: <REASON>`; --fields prints a table.

## `cargo crumbkit tool-skill draft`

Write the generated sections of a tool's SKILL.md from its commands and exported usage

### Arguments

- `--bin <NAME>`: Build this binary of the current workspace and draft its skill from its commands. Required.
- `--skill <FILE>`: Draft this Markdown file \[default: skill/SKILL.md in the binary's package\]
- `--usage <DIR>`: Rank the most-used commands from the exported usage files (\*.jsonl) under this directory
- `--top <N>`: List at most this many of the most-used commands. Default: `10`.
- `--check`: Write nothing, and exit with 1 when a draft would change a section

### Examples

Check that a skill file holds the sections that a draft from usage writes.

```sh
cargo crumbkit tool-skill draft --bin shelf --skill tests/fixtures/shelf-skill-drafted.md --usage tests/fixtures/shelf-usage-export --check
```

Check the sections without usage, which keeps the usage section.

```sh
cargo crumbkit tool-skill draft --bin shelf --skill tests/fixtures/shelf-skill-drafted.md --check --json
```

### Columns

- `section`: The section's name: description, jobs, usage or lists.
- `status`: What the draft did: written, unchanged, would-change under --check, kept without text to write, or unmarked when the file has no markers for the section.

Effects: destructive, idempotent, open-world, runs a program the caller names.

Writes: replaces existing data, without a version check.

## `cargo crumbkit skills`

Install cargo crumbkit's own skill

### Commands

- [`cargo crumbkit skills install`](#cargo-crumbkit-skills-install): Install cargo crumbkit's skills into each agent skills directory that exists
- [`cargo crumbkit skills check`](#cargo-crumbkit-skills-check): Check that each installed copy of cargo crumbkit's skills matches this cargo crumbkit
- [`cargo crumbkit skills print`](#cargo-crumbkit-skills-print): Print cargo crumbkit's skill

## `cargo crumbkit skills install`

Install cargo crumbkit's skills into each agent skills directory that exists

### Arguments

- `--dir <DIR>`: Install into this skills directory in place of the agent skills directories
- `--force`: Replace a file or a link that install did not write with the skill's own folder

### Examples

Install cargo crumbkit's skills into each agent skills directory that exists.

```sh
cargo crumbkit skills install
```

Install cargo crumbkit's skills, replacing a file or a link that install did not write.

```sh
cargo crumbkit skills install --force
```

### Columns

- `state`: What install did: failed, skipped, written or unchanged.
- `skill`: The skill's name, which names its folder in each skills directory, such as `shelf`.
- `dirs`: The skills directories that share this copy, as named. Directories that resolve to one place through a symbolic link share one copy.
- `reason`: Why install skipped or failed, or what it replaced under --force, such as `linked to /src/shelf/skill`, or null.

### Columns that `--long` adds

- `path`: The SKILL.md file that install wrote or left, or the skill's other file whose write failed, at its real path.

Effects: additive, idempotent, closed-world.

## `cargo crumbkit skills check`

Check that each installed copy of cargo crumbkit's skills matches this cargo crumbkit

### Arguments

- `--dir <DIR>`: Check this skills directory in place of the agent skills directories

### Examples

Report each agent skills directory where cargo crumbkit's skills are missing or differ.

```sh
cargo crumbkit skills check
```

### Columns

- `state`: Whether the copy is the binary's: missing, differs, unreadable, linked or current.
- `skill`: The skill's name, which names its folder in each skills directory, such as `shelf`.
- `dirs`: The skills directories that share this copy, as named. Directories that resolve to one place through a symbolic link share one copy.
- `reason`: Why the copy is missing a file, differs, cannot be read or is linked, such as `written by shelf 0.2.0`, `REFERENCE.md is missing` or `linked to /src/shelf/skill`, or null.

### Columns that `--long` adds

- `path`: The SKILL.md file that was checked, at its real path.

Effects: read-only, closed-world.

## `cargo crumbkit skills print`

Print cargo crumbkit's skill

### Examples

Print cargo crumbkit's skill.

```sh
cargo crumbkit skills print
```

Effects: read-only, closed-world.

## `cargo crumbkit commands`

Explore cargo crumbkit's commands

### Commands

- [`cargo crumbkit commands list`](#cargo-crumbkit-commands-list): List a branch of cargo crumbkit's commands with their arguments, examples and columns

## `cargo crumbkit commands list`

List a branch of cargo crumbkit's commands with their arguments, examples and columns

### Arguments

- `<PATH>`: The names of the commands below the root that lead to the branch, such as `books list`. Takes more than one value.
- `--limit <N>`: Print at most this many rows; without it, text prints at most 20. Default: `25`.
- `--all`: Print every row

### Examples

List every command.

```sh
cargo crumbkit commands list
```

### Columns

- `path`: The command line that runs the command, such as `shelf books list`.
- `about`: The command's one-line description, or its full description when it has no one-line description.

Effects: read-only, closed-world.

## `cargo crumbkit schemas`

Explore cargo crumbkit's JSON documents

### Commands

- [`cargo crumbkit schemas list`](#cargo-crumbkit-schemas-list): List the JSON documents that cargo crumbkit prints, with a description of each
- [`cargo crumbkit schemas show`](#cargo-crumbkit-schemas-show): Print the JSON Schema of each document

## `cargo crumbkit schemas list`

List the JSON documents that cargo crumbkit prints, with a description of each

### Arguments

- `--limit <N>`: Print at most this many rows; without it, text prints at most 20. Default: `25`.
- `--all`: Print every row

### Examples

List every document that cargo crumbkit prints.

```sh
cargo crumbkit schemas list
```

### Columns

- `id`: The document's id, such as `shelf/books-list/v1`, which `schemas show` takes.
- `kind`: output when a command prints the document with its schema id, unwrapped when a command prints it without the envelope that holds its schema id, and file when it is a file format that users write and no command prints.
- `form`: stream when a command prints the document as a stream, one document on each line as each row arrives, and document when a command prints it once or it is a file format.
- `description`: What the document holds, in one line.

### Columns that `--long` adds

- `commands`: The command lines that print the document. It is empty for the failure document, which every command prints when it fails with --json, and for a file format.

Effects: read-only, closed-world.

Text: one line per row, `<ID>`; --fields and --long print a table.

## `cargo crumbkit schemas show`

Print the JSON Schema of each document

### Arguments

- `<ID>`: The ids of the documents that `schemas list` lists, separated by spaces. Required. Takes more than one value.

### Examples

Print the JSON Schema of the document that weigh prints.

```sh
cargo crumbkit schemas show crumbkit/weigh/v1
```

### Columns

- `id`: The document's id, such as `shelf/books-list/v1`.
- `schema`: The document's 2020-12 JSON Schema.

Effects: read-only, closed-world.
