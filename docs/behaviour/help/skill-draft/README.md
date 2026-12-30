# Skill draft

This page covers `cargo crumbkit tool-skill draft`, which writes the generated
sections of a tool's agent skill from the tool's commands and, when given,
its exported usage. [cargo-crumbkit](../../../../crates/cargo-crumbkit/README.md)
describes the binary, and the [skill check](../skill-check/README.md)
checks the command lines that the draft writes.

Why: ADR-0194 and ADR-0319.

## Running it

`cargo crumbkit tool-skill draft --bin <NAME>` builds the binary and reads its
command tree as [`weigh`](../weight.md) does, so it shares weigh's
`crumbkit::tool::*` failures. It drafts `skill/SKILL.md` in the binary's
package, or the Markdown file that `--skill <FILE>` names. A file that
exists but cannot be read fails with `crumbkit::skill::unreadable`, and a
file that cannot be written fails with `crumbkit::skill::write_failed`.

## Generated sections

The draft rewrites only the lines between the two markers of a section and
leaves every other byte of the file alone, line endings included. A section
named `jobs` looks like this:

```markdown
<!-- crumbkit:generated jobs -->
## Jobs
...
<!-- /crumbkit:generated jobs -->
```

Each marker is a line of its own, and spaces around it are allowed. In the
YAML frontmatter, where an HTML comment would be a value, the markers are
YAML comments: `# crumbkit:generated description` and
`# /crumbkit:generated description`. The YAML form counts only inside the
frontmatter, which starts with a `---` first line and ends at the next
`---` line, and the HTML form counts only after it, because `# ...` in the
body is a heading. A marker inside a fenced code block, opened by three or
more backticks or tildes, is an example and does not count, so a skill can
show the markers. A start marker without its end marker fails with
`crumbkit::skill::unclosed_section`, which names the line.

The generated text takes the line ending of its start marker's line, so a
file with CRLF line endings keeps them.

The draft writes four sections:

- `description` is the frontmatter line `description: "<about>"`, with the
  about text of the tool's root command as a JSON string, which YAML reads
  as a double-quoted string.
- `jobs` is a table with one row for each command under each goal heading
  of the tool's help pages, with the command's about text.
- `usage` is the most-used commands, described below.
- `lists` is one paragraph that says what `commands list`, `schemas list`
  and `schemas show` print, described below.

A section without markers is left out and reported as `unmarked`. An author
who wants to write the description by hand deletes its two marker lines.

When the file is missing, the draft writes a skeleton: frontmatter with the
tool's name and the `description` section, a heading, an HTML comment where
the author writes the hand-written text, and the `jobs` and `usage`
sections.
The skeleton has no `lists` section, so an author who wants it adds its
two markers where the paragraph belongs.

## The lists paragraph

The `lists` section is one paragraph, so it fits in a skill, a README or
any other Markdown file that `--skill` names. For a tool called trew it
reads:

```markdown
`trew commands list` prints the first 20 top-level groups with the number of commands in each, and `trew commands list --all` prints one row for each command. `trew commands list --all --json --full` adds each command's arguments, examples and columns. `trew schemas list` prints the first 20 document ids, one on each line, and `trew schemas list --all` prints every one. `trew schemas show <ID>...` prints the JSON Schema of each.
```

The command tree gives each command's whole command line, below the tool's
help root when it has one, such as `cargo crumbkit commands list`, and
whether the tool has `schemas list` and `schemas show`. The sentences about
a command the tool lacks are left out. A tool without a visible `commands
list` gets no paragraph, and the section reports `kept`.

What each command prints without flags is behaviour of the crumbkit
library that the tree does not state, so cargo-crumbkit holds the wording.
The number of rows is `crumbkit::TEXT_ROWS`, which caps the text of
`commands list` and of a listing, and for `schemas list` the smaller of it
and the default of its `--limit`. The wording describes crumbkit from the
oldest release that prints what it says, 0.10.0, to cargo-crumbkit's own
release. When the file marks the `lists` section, the draft reads the
crumbkit release that the binary's package depends on directly, from the
resolve graph of `cargo metadata --format-version 1`, matching the
dependency's package name, so a renamed dependency counts and a crumbkit
that the lock holds only for another package, a build script or the tests
does not. A release outside the range fails with
`crumbkit::skill::version_skew`, which names both ends of the range, and
the fix is the cargo-crumbkit release that matches the tool's crumbkit. A
release that `cargo metadata` cannot give fails with
`crumbkit::skill::version_unknown`. A file without `lists` markers runs no
`cargo metadata`.

A crumbkit bump that changes what these commands print by default
therefore fails `tool-skill draft --check` in CI until the same change
redrafts the paragraph. A cargo-crumbkit release older than this one
ignores the `lists` markers, so its `--check` checks nothing there.

## Most-used commands

`--usage <DIR>` names a directory of exported usage, the JSON lines that
`<tool> self runs export --json` prints (see
[usage export](../../usage-log/export/README.md)). The draft reads every
`*.jsonl` file under the directory and its subdirectories, so a directory
laid out as `<host>/<day>.jsonl` holds the exports of several machines. A
run whose span id it has already read is skipped, and a non-empty line that
is not an exported record is counted as unreadable. A directory that does
not exist, or a file that cannot be read, fails with
`crumbkit::usage::unreadable`.

The draft ranks each command by its runs × (1 + the share of its runs that
were wasted), which equals its runs plus its wasted runs. A run is wasted
when it exited with a code other than 0, or when it is a retry: the run
before it in the same session, ordered by `at`, ran the same command and
failed. Runs that print a help page and runs of the root command are not
ranked and are not counted as the run before another, so a failure, a look
at `-h` and a second try count as a retry. Only commands without
subcommands are ranked. Equal scores rank by command path.

Runs of another tool, and runs of a command that the tool no longer has,
are ignored, and the summary counts them. The count leaves out help pages
and runs of a root command, which are never ranked, so it counts only runs
that the ranking would otherwise have ranked. `--top <N>` caps the section at
`N` commands, 10 by default.

Each entry is one code span with the command and up to three of its most
common flags in help notation, followed by the command's about text:

```markdown
- `shelf books list [--limit N] [--all] [--json]`: List the books in the catalogue, in id order
```

A flag that the command no longer accepts is left out. The skill check
reads the span, so each entry names real commands and flags.

Without `--usage`, or when the directory holds no run of a ranked
command, the `usage` section keeps its text and is reported as
`kept`. A draft in CI without the exports then leaves the section that a
draft with them wrote.

## Output

The result is the `crumbkit/tool-skill-draft/v1` document, which
[the schema](../../../../crates/cargo-crumbkit/schemas/tool-skill-draft-v1.json)
describes. It holds one row for each section, with its name and its status:
`written`, `unchanged`, `would-change`, `kept` or `unmarked`. The summary
names the file and the tool, and counts the runs that the usage holds, the
runs it ignored and the unreadable lines. The text leaves out the ignored
runs when there are none.

```text
Drafted skill/SKILL.md for shelf from 18 runs, and ignored 2 that name a command shelf no longer has or another tool.
SECTION      STATUS
description  written
jobs         written
usage        written
lists        unmarked
```

`--check` writes nothing. Each section that a draft would change is
reported as `would-change` and listed first, and the run exits with 1, so
CI can run `cargo crumbkit tool-skill draft --check` beside
`cargo crumbkit tool-skill check`.

## Tests

Unit tests rank hand-built runs, rewrite sections between markers, and
draft a file from a fixed command tree. The lists paragraph is rendered
with and without schemas, below a help root and for a cargo subcommand,
and one test holds its wording beside the oldest release it describes, so
a change of the wording or of `TEXT_ROWS` without a new oldest release
fails. The version guard is tested at both ends of its range, and the
crumbkit dependency is read from a lock that holds two crumbkits and a
renamed one. End-to-end tests build shelf, draft
a skill file from the exported usage in
`crates/cargo-crumbkit/tests/fixtures/shelf-usage-export`, compare it with
`shelf-skill-drafted.md`, keep the hand-written text of a stale file, and
run `tool-skill check` on the drafted file.

Why: ADR-0194 and ADR-0319.
