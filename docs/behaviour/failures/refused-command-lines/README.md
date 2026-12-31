# Refused command lines

This page is part of [Failures](../README.md).

A command line that clap refuses, an unknown `--fields` name, and a view flag
that the command or another typed view flag rules out fail with the one
fixed code `<tool>::cli::usage`. Their fields name the refused `argument`,
its `value` or the unknown `subcommand`, as clap reports them. A refused
command line's recovery runs the `-h` of the deepest typed command that has
a help flag, even a hidden one, unless the tool's functions below return a
hint or a call that it keeps, or the line sets a `--limit` above its
[bound](../../output/listings/README.md#an-upper-bound-on---limit). A command
that turned its help flag off, such as a hidden leaf that answers a shell's
completion requests, has no `-h` page, so the recovery names the nearest
command above it with a help flag. When no command on the typed path has a
help flag, the recovery offers no step and its reason says so. A refused
command line exits with 2 unless the tool record lists another code
([exit codes](../exit-codes.md)).

A command line that names a group with visible subcommands, without a
subcommand or a `--`, is not a refusal: it prints the group's short `-h` page on
standard output and exits 0, as `-h` on the group does, and the usage log
records it as a help run. The bare root and a group followed by `--` stay
refusals. For a tool whose `Help::root` names a subcommand, that subcommand
named alone counts as the bare root. A group followed by `--` prints the group's `-h` page on standard
error in text, with no `error:`, `help:` or `code:` line, and exits with the
code of a refused command line. Its failure
document says that the group needs a subcommand and names the group's
visible subcommands in the order that the tool declares them, as in
``the command `shelf books` needs a subcommand: list, show, summarize, remove``.
A hidden subcommand is left out. A command line that stops at a leaf that
needs arguments says that the command needs arguments.

In text, a refusal from clap prints clap's usage under the `error:` line,
one `usage:` line for each form that clap prints, as in
`usage: shelf books show <ID>...`. The usage names the tool as help does.
clap leaves out options the line does not need, so it can differ from
help's usage line. clap prints a usage only with its
`usage` feature, which clap's default features enable, and never for an
empty value, a value outside the possible values, or a value that an
argument's parser rejects. A refusal that crumbkit words
itself, for a view flag, an unknown `--fields` name or a `--limit` above
its bound, prints no usage line. The failure document holds no usage.

A command line that leaves out a required argument with possible values
names the argument's visible possible values right after the argument, in
the form that clap uses for an invalid value, as in
`the following required arguments were not provided: <SHELL> [possible values: bash, fish, zsh]`.
A missing argument without possible values is named alone. A refusal that
names several missing arguments separates them with commas, as in
`the following required arguments were not provided: <SHELL> [possible values: bash, fish, zsh], <DIR>`.

A leaf may declare a function with `Leaf::refusal_alternatives` that builds
calls from a refusal of a command line that reaches the leaf, such as the
refused line with the refused value corrected. A tool record may declare one
such function with `Failures::refusal_alternatives` for every command whose leaf
sets none, and a leaf's own function replaces it. The refusal keeps each call
that renders and whose line parses, in the order that the function returned
them. The first kept call becomes the recovery, and the `-h` call becomes the
first alternative, followed by the other kept calls. A path without a help flag
has no `-h` call, so the other kept calls follow the recovery alone. With no
kept call, the `-h` call, or the recovery without a step, stays the recovery. A
`--limit` above its bound keeps its `--all` recovery and offers the kept calls
after crumbkit's own alternatives. The refusal drops the calls it does not keep
with no warning or trace event, so a function may return a
correction that it has not checked, and a trace never holds the caller's values.

A function that a leaf declares with `Leaf::refusal_hint`, or that the tool
record declares with `Failures::refusal_hint` for a leaf that sets none, may
return a sentence for a refusal of a command line that reaches the leaf. The
function reads the leaf's command, the kind of clap's error
and the words from its `RefusalContext`, so it can tell the caller of a command
whose last positional takes the words after `--` to put an unknown flag there.
When it returns a sentence, the sentence becomes the recovery as a hint: the
first `help:` line in text, and a `hint` in the failure document. The `-h` call
becomes the first alternative, followed by the kept calls in their order. When
it returns `None`, the refusal recovers as the paragraph above says. A `--limit`
above its bound keeps its `--all` recovery and offers the sentence after
crumbkit's own alternatives and before the kept calls.

[Parsing](../../parsing/README.md) covers when `parse` refuses a command line.

Why: ADR-0001, ADR-0056, ADR-0030, ADR-0078, ADR-0106, ADR-0118, ADR-0225, ADR-0123,
ADR-0124.
