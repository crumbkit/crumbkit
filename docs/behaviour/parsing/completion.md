# Shell completion

This page covers how a tool answers a shell's completion request through
crumbkit's `complete` cargo feature. The rustdoc of
[`complete`](../../../crates/crumbkit/src/complete.rs) gives the registration
line for each shell.

## Answering a request

The `complete` feature answers a shell's completion request through
clap_complete's dynamic completion. A shell asks by running the tool with the
completion variable set to the shell's name, once to register and once per
Tab press. The variable is `COMPLETE`. The feature is off by default,
so the default build has no completion code and no clap_complete.

A tool's `main` calls `crumbkit::complete` first, before
`crumbkit_usage::start`, and passes the function that builds the command it parses
against. crumbkit calls the function only for a completion request, so an
ordinary run builds its command once and no run clones the tree. A tool that
hides commands at run time does so inside that function, so completion
offers what parsing accepts.

`complete` never exits the process. The answer goes through crumbkit's
`Sink` whole or not at all. A completion never prints a failure into the
shell, because the shell shows standard error over the person's prompt. An
unknown shell, a command line that clap_complete cannot complete and a failed
write give exit code 1 and write nothing.

Why: ADR-0048, ADR-0003, ADR-0293.

## The completion variable

The completion variable stays set for the rest of the run, because removing
an environment variable needs unsafe code, which RUST-2 forbids. A custom
completer that runs another clap_complete tool as a child removes the
variable from the child's environment itself.

`crumbkit::events::observe` installs no [run observer](../run-observer/README.md)
for a run whose completion variable asks for completion, by the same rule
that `complete` reads. The [usage log](../usage-log/README.md) therefore
writes no line for a Tab press, even when a tool starts the log first or
calls clap_complete directly.

Why: ADR-0048, ADR-0029, ADR-0057.

## Installing the registration

A tool built with the `complete` feature can mount `completion install`,
`completion check` and `completion print` from `crumbkit::completion`, as
shelf does. Each acts on one shell: the one that `--shell` names, or the
one whose file stem `SHELL` holds. An unset or unknown `SHELL` fails with
`<tool>::shell::unset` or `<tool>::shell::unknown`, and the hint names
`--shell`.

`print` prints clap_complete's registration script, which runs the tool by
the name that the person types, so the shell finds it on `PATH`. `install`
writes that script where the shell loads completions without a startup-file
edit: fish's `$XDG_CONFIG_HOME/fish/completions/<tool>.fish`, bash's
`$BASH_COMPLETION_USER_DIR/completions/<tool>` or
`$XDG_DATA_HOME/bash-completion/completions/<tool>`, and zsh's `_<tool>` in
`~/.zfunc` when it is on `FPATH`, else in the first `FPATH` directory inside
the home directory, else in `~/.zfunc` with a note, printed when install
writes the file, that gives the `fpath` line to add before `compinit`. The XDG
directories default to `~/.config` and `~/.local/share`. Elvish and
PowerShell have no completion directory, so `install` and `check` fail
with `<tool>::shell::no_directory` and `print` serves them.

The home directory comes from `HOME`, or `USERPROFILE` on Windows, and
never from the password database, so a run with a cleared environment
writes only under the XDG directories that it names. Install marks its
file with a comment that names the tool, after zsh's `#compdef` line, and
replaces only a marked file. It skips any other file, or a link to one,
unless `--force` replaces the file or the link itself. It writes through a
new temporary file, as [durable files](../durable-files.md) describes, and
skips a temporary name that is already taken. Where it found no file, it
links the new file to the path, which fails when a file appeared there in
the meantime. Where it found its own file, it renames the new file over it
only when the file's length, modification time and, on Unix, device and
inode number are still those it read. Either way, a file that something
else wrote during install stays, and the row is skipped. The zsh file
also calls its completion function, so the first Tab press of a session
completes. `check` lists only a missing, differing or unreadable file and
exits with 1 when there is one.

Why: ADR-0195, ADR-0192, ADR-0027.

## Hidden names

The candidates follow clap_complete's rule for hidden items. A hidden
subcommand, flag or alias is left out whenever a visible one matches the typed
word, and a word that matches only hidden names completes to them. So `shelf
books ls` completes when `ls` is a hidden alias of `list`, and `shelf al`
completes to the hidden `aliases`. This is the one place where crumbkit prints a
hidden name that the caller typed only in part.

Why: ADR-0048, ADR-0015.

## Stability and tests

clap_complete's dynamic completion sits behind its `unstable-dynamic`
feature, which clap leaves outside its semver promise. crumbkit requires
`~4.6.11`, which allows 4.6 patch releases only, and a crumbkit minor release
may change what the `complete` feature offers and how a shell registers it
([public API](../adoption/README.md)).

crumbkit has no help topic for completion, because completion serves a
person at a shell and a topic would add a name to every root help page that
agents read. A tool tells its users to run `completion install`, or gives
them the registration line. crumbkit's tests
complete shelf's tree and check that hidden commands and aliases are left
out, and crumbkit-test has no completion check for tools.

Why: ADR-0048, ADR-0002.
