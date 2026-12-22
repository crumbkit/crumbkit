# ADR-0279. Skill check reads installed tools and a skills folder that names several

- Date: 2026-12-22
- Status: accepted
- Supersedes: ADR-0200, which it amends

## Context

`cargo crumbkit tool-skill check --bin <NAME>` builds one binary of the
current workspace and checks the command lines that start with its root's
name. A person's installed skills sit outside any workspace, in a folder
such as `~/.claude/skills`, and one skill names several tools. That folder
is often a symbolic link whose entries are links into another checkout,
and the walk of ADR-0200 does not follow a link to a folder. Hidden folders
there, such as `.trash`, hold stale copies of skills.

Some tools run commands through a dispatcher. A tool's `call` command can
run `tasks.add`, a capability of a plugin, and accept `<tool> tasks add` as
a short form of `<tool> call tasks.add`. Such a tool lists only the
capabilities of the plugins that are on, and only where it runs, such as
inside a project folder that turns plugins on. A command of a plugin that
is off there is then missing from the list, as a removed command is.

## Decision

- `--installed <NAME>`, which repeats, reads each tool's command tree from
  the first executable file of that name in the absolute folders of
  `PATH`. A name that holds a path separator names no tool. It conflicts
  with `--bin`, needs `--skill`, and builds nothing. The only command that
  the check runs of each tool is `commands list --all --json --full`,
  with a cleared environment and temporary XDG folders, as `--bin` runs
  it, in the current folder, so a tool that lists more where it runs
  lists what it lists there. A name not on `PATH` fails with
  `crumbkit::tool::not_installed`, which names it.
- One run checks every Markdown file under `--skill` against every named
  tool. A command line belongs to the tool whose root's name is its first
  word, with ADR-0193's rule for a tool that runs under another program.
  Two tools whose roots share a name fail with `crumbkit::skill::shared_root`
  before any row prints, unless both run under another program, as two
  cargo subcommands do, with no subcommand name in common.
- The walk follows a symbolic link to a folder. It reads each folder once
  by its canonical path, so a link that loops ends, and a folder that two
  paths reach is read at the first path in path order. It skips every
  entry whose name starts with `.`. A row names the path through the
  links that reached the file. A link whose target does not exist fails
  with `crumbkit::skill::unreadable`, which names the link. This amends
  ADR-0200 for `--bin` too.
- A dispatcher is a command with a subcommand whose name holds a dot, such
  as `call` with `books.add`, or a command that `--short-form` or
  `--skip-group` names. Below a dispatcher, a word such as `lint.run`
  names the command `run` in the group `lint`. When the dispatcher lists
  other commands of the group, a missing one fails as any missing command
  does: "`lint.run` is not a command of `shelf call`". When it lists none,
  the reason is "`shelf call` lists no command in group `lint` where its
  list was read, so that group is off there or removed".
- `--short-form '<root> <dispatcher>'` reads `<root> <A> <B> ...`, when `A`
  is not a command of the root and `B` is not a flag, as
  `<root> <dispatcher> <A>.<B> ...`. The root's own flags may come first.
- `--skip-group '<dispatcher> <group>'` passes the command lines of that
  group unchecked. They get no row and do not count in `checked`. The
  summary's new optional field `skipped` counts them, and is present only
  when `--skip-group` is given.
- A bare capability such as `books.add` or a file name such as
  `review.jsonl` is not a command line, because a command line starts with
  a root's name, so it gets no row.
- The document stays `crumbkit/tool-skill-check/v1` (ADR-0007). `skipped`
  is optional, and `tool` names every tool, as in "Checked 240 shelf and
  till command lines in skills, 2 failed and 3 were skipped."

## Consequences

A person can check their installed skills against their installed tools
in one run, with no checkout. A skill that names a disabled plugin's
command fails until the run passes `--skip-group` for that group, and a run
outside the folder where a tool turns its plugins on fails every
dispatched line, with a reason that says where the list was read.

The check reports a line that a tool accepts through a former name that
its list leaves out, such as a renamed capability that the tool still
dispatches. A `--skip-group` for that group would hide every removed
command of the group, so the line is reworded instead. A capability named
alone in prose gets no row, so a reader who renames one searches the
files for it.

An author who uses `--bin` with a `skill` folder that holds links or dot
entries sees the links followed and the dot entries skipped.

Considered: a rule for bare `group.name` spans, which mistakes file names
such as `review.jsonl` for commands; reading each tool's commands through
a wrapper that the person names, which runs more than `commands list`;
running each tool with the person's environment, which lets a run read and
write the person's own configuration and logs; following links without the
visited set, which loops; keeping hidden entries, which fails on stale
copies in `.trash`; a new document version, which the optional field does
not need.
