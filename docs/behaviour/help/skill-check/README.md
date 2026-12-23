# Skill check

This page covers `cargo crumbkit tool-skill check`, which checks every command
line in a tool's agent skill against the tool's commands.
[cargo-crumbkit](../../../../crates/cargo-crumbkit/README.md) describes the
binary.

Why: ADR-0193, ADR-0200, ADR-0279.

## Running it

`cargo crumbkit tool-skill check --bin <NAME>` builds the binary and reads its
command tree as [`weigh`](../weight.md) does, so it shares weigh's
`crumbkit::tool::*` failures. A binary named `cargo-<name>` is a cargo
subcommand, so the check, `weigh` and `docs` run it with `<name>` as its
first word, as cargo does, and
`cargo crumbkit tool-skill check --bin cargo-crumbkit` checks cargo
crumbkit's own skill.

The check reads every Markdown file under `skill` in the binary's package,
subfolders included, in path order. A Markdown file is a file whose
extension is `md` in any ASCII case, so one run checks `skill/REVIEW.md`,
`skill/SKILL.md` and `skill/lending/SKILL.md`. `--skill <PATH>` names
another folder, which is read the same way, or one Markdown file, which is
checked alone.

The walk follows a symbolic link to a folder and reads a link to a
Markdown file. It reads each folder once, by its canonical path, so a link
that loops back to a folder above it ends, and a folder that two paths
reach is read at the first path in path order. It skips every file and
folder whose name starts with `.`, such as `.trash`. A row names the path
through the links that reached the file, such as `skills/pr/SKILL.md`
when `skills/pr` is a link.

A file or folder that cannot be read fails with
`crumbkit::skill::unreadable`, which names it. A path that does not exist
fails this way and names itself, so a package with no `skill` folder fails
naming `skill` in the package. A link whose target does not exist fails
this way, names the link and stops the run. A folder that holds no
Markdown file fails with the same code and names `SKILL.md` in that
folder.

## Checking installed skills against installed tools

`cargo crumbkit tool-skill check --installed <NAME> --skill <PATH>` builds
nothing. It reads the tool's commands from the first executable file
called `<NAME>` in the folders that `PATH` lists, and skips each folder of
`PATH` that is not absolute. A name that holds a path separator names no
tool. `--installed` repeats, so one run checks a folder of skills, such as
`~/.claude/skills`, against several tools:

```sh
cargo crumbkit tool-skill check --installed shelf --installed till --skill ~/.claude/skills
```

`--installed` conflicts with `--bin` and needs `--skill`. A name that is
not on `PATH` fails with `crumbkit::tool::not_installed`, which names it.

The only command that the check runs of each tool is
`<NAME> commands list --all --json --full`. It runs with a cleared
environment, with the four XDG folder variables pointing into a new
temporary folder that the check deletes when it ends, and in the current
folder, as `--bin` runs it. A tool that lists more commands in some
folders, such as one that lists the commands of the plugins that a
project turns on, lists what it lists in the folder that the check runs
in, so run the check there.

A command line belongs to the tool whose root's name is its first word.
Two tools whose roots share a name fail with
`crumbkit::skill::shared_root` before any row prints, unless both run
under another program, as two cargo subcommands run under `cargo`, with
no subcommand name in common.

### Dispatchers and plugin commands

A dispatcher is a command that runs commands named `<group>.<name>`, such
as `shelf call` running `books.add`. The check treats a command as a
dispatcher when one of its subcommands has a dot in its name, or when
`--short-form` or `--skip-group` names it. Below a dispatcher, a word such
as `lint.run` names the command `run` in the group `lint`:

- When the dispatcher lists other commands of the group, a missing one
  fails as any missing command does, with the reason
  ``"`lint.gone` is not a command of `shelf call`"``.
- When it lists no command of the group, the reason is
  ``"`shelf call` lists no command in group `lint` where its list was
  read, so that group is off there or removed"``. The group may be a
  plugin that is off in the folder where the check ran, or it may be
  gone.
- A placeholder in place of the name, as in `shelf call books.<NAME>`,
  passes when the group is listed.

`--short-form 'shelf call'` reads a line such as `shelf books add`, whose
second word is not a command of `shelf` and whose third word is not a
flag, as `shelf call books.add`. The root's own flags may come before it,
so `shelf -C <DIR> books add` reads as `shelf -C <DIR> call books.add`.
A line whose words make no `group.name`, such as `shelf lsit /books`,
and a line of clap's `help` subcommand, such as `shelf help ls`, are
checked as written. The reader misses grouped short flags such as
`-qC <DIR>`, and such a line fails on its group's word.

`--skip-group 'shelf call lint'` passes the command lines of the group
`lint` of `shelf call` unchecked. They get no row and do not count in
`checked`, and the summary counts them in `skipped`. Pass it for each
plugin that is off where the check runs.

The check has two known limits here:

- A capability named alone, such as `books.add` in prose, gets no row,
  because a command line starts with a root's name. A file name such as
  `review.jsonl` gets no row for the same reason. After a rename, search
  the skill files for the old name.
- A tool may still accept a former name that its list leaves out, as an
  alias of a renamed capability. The check reports a line that uses it.
  Reword the line. A `--skip-group` for its group would hide every removed
  command of the group, which the check exists to find.

## What counts as a command line

The check reads every inline code span and every non-empty line of every
fenced code block. A piece of code is a command line when its first word is
the name of the tool's root command, such as `shelf`, after an optional
`$ ` prompt. Other code, such as `git status`, is not checked. When the
root's name differs from the binary's name, the tool runs under another
program, as cargo-crumbkit's root is `cargo`. A command line then also needs
a second word that names a subcommand of the root, so `cargo crumbkit weigh`
is checked and `cargo test` is not.

The check splits a command line into words as a POSIX shell does: single
and double quotes and backslashes join words, and an unquoted `|`, `&`,
`;`, a `#` that starts a word, or a redirection such as `> out.txt` or
`2>/dev/null` ends the command. A word that starts with `<` and a letter
runs to the next `>`, so `<file name>` is one word, and so does a `<`
after `=`, as in `--format=<FORMAT>`. A command line of a fenced block
whose quote is still open at its end is read with the following lines of the block,
joined by newlines, until the quote closes, as a shell reads a quoted
string across lines, and its row names the first line. A newline outside
quotes ends the command. A quote that the block or the inline span never
closes fails the command line.

The reader skips indented code blocks and code spans that run over a line
break.

## What the check accepts

The words walk down the tree from the root:

- A word that names a subcommand of the current command moves to it.
- A flag must be one that the current command declares, by its long or
  short name, or a global flag of a command above it. `-h`, `--help`, `-V`
  and `--version` are always accepted. Short flags may be grouped, as in
  `-qn 5`, and a value may follow `=`, as in `--limit=5`.
- A flag that takes a value must get one. The next word is its value
  unless it is `--` or another long flag.
- A flag whose argument has `value_optional` in `commands list`, which
  help shows as `--stalled [<true|false>]`, may stand alone. It takes the
  next word as its value only when that word does not start with `-`, as
  clap does.
- A value must be one of the argument's possible values when the argument
  lists them. For an argument that takes many values, each part between
  commas must be one.
- Any other word fills the next positional argument. A word left over when
  the command has no positional argument for it fails.
- `--` ends the check, and the words after it are not checked.

Placeholders and help notation follow these rules:

- A word in capitals, such as `NAME` or `TASK_ID`, or in angle brackets,
  such as `<name>`, counts as any value.
- `...`, `[OPTIONS]` and an optional placeholder such as `[ID]` count as
  nothing. `ID...` counts as `ID`, and the brackets of `[--limit N]` are
  dropped, so `--limit N` is checked.
- A placeholder or the word `help` where a subcommand belongs, as in
  `shelf COMMAND -h` or `shelf help books`, ends the check.

A missing required argument passes, because a skill names a command in
prose without its arguments. The check also accepts a line that clap would
refuse for a rule across arguments, such as two conflicting flags, or for
a flag given twice. It refuses a command alias and several words after a
flag that takes many values, because `commands list` does not say which
commands have aliases or how many values an argument takes. It also
refuses a bare flag whose value is optional when the tool was built with a
crumbkit older than the `value_optional` field.

## Output

The result is the `crumbkit/tool-skill-check/v1` document, which
[the schema](../../../../crates/cargo-crumbkit/schemas/tool-skill-check-v1.json)
describes. It holds one row for each command line, with the file, the line
number, the command line and the reason it fails, or `null` when it
passes. Failing rows come first, and each group is in path order and then
line order. The summary names the file or folder that was checked in
`file` and the tools in `tool`, and counts the command lines and the
failures. With `--skip-group`, it also counts the skipped lines in
`skipped`, and the text says so, as in `Checked 240 shelf and till
command lines in skills, 2 failed and 3 were skipped.`

The default text prints the summary and one line for each failing row:

```text
Checked 9 shelf command lines in skill, and 3 failed.
skill/REVIEW.md:8: shelf books list --author Austen: `shelf books list` has no flag `--author`
skill/SKILL.md:6: shelf books lsit: `lsit` is not a command of `shelf books`
skill/SKILL.md:7: shelf books list --limit: `--limit` needs a value
```

`--long`, `--fields` and `--json` list every row. The run exits with 1 when
any row fails, so CI can run the check.
