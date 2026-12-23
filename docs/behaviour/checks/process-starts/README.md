# Process starts

`check_process_starts` holds a tool to KIT-9 of the `crumbkit` profile: every
child process that the tool starts has a time limit, or the code says why it
has none. `conventions!` runs it on the package whose integration test calls
the macro, and it reads only that package's `src/` folder.

## Starts outside `crumbkit_process::run`

clippy already refuses `Command::spawn`, `status` and `output` and the
`Child` type, so a start outside `crumbkit_process::run` or
`crumbkit_child::hand_over` carries an `#[expect]` or `#[allow]` of
`clippy::disallowed_methods` or `clippy::disallowed_types`. The check fails
such an attribute when it covers a call of `spawn`, `status` or `output` with
no arguments, or, for `disallowed_types`, the name `Child`, and its reason
starts with neither mark:

- `no limit: <why>`: the child must outlive any deadline, such as a
  long-lived service, a job that its user owns, or a program run for a
  person at a terminal.
- `own limit: <how>`: the code sets its own deadline and output limit, such
  as a wait that kills the child.

A file's inner attribute, `#![expect(...)]`, covers the whole file and is
read too. As for clippy, an attribute on an outline module, such as
`#[expect(...)] mod git;`, and an inner attribute of a crate root such as
`lib.rs` or `main.rs` also cover the files that those modules bring in, so a
start in `git.rs` needs a mark on the attribute in the declaring file. The
check finds a module's file at `name.rs` or `name/mod.rs`. A module that names
its file with `#[path]`, or whose file it cannot find or parse, counts as a
start, so its attribute needs a mark. A long-lived child is a legitimate
answer, and the failure text says so.

## `RunOptions` with no deadline

`RunOptions::new()` and `RunOptions::default()` have no deadline, so a run
through them can wait for ever. A function or method that builds one also
calls `.deadline(` in its body, closures included. Otherwise the comment
directly above the statement that builds the options starts with
`// no limit: <why>`. A `Cancel` alone does not count, because nothing ends
the run unless something cancels it. The mark is a comment because no clippy
lint fires on `RunOptions::new()`.

## What the check skips and cannot see

It skips test code: files named `tests.rs`, folders named `tests`, and items
marked `#[cfg(test)]` or `#[test]`. It reads names, not types, so it cannot
see:

- options built in one function and passed to another; a function that
  leaves the deadline to its caller needs `// no limit: <caller> sets the
  deadline`;
- a deadline set on one branch only;
- a deadline that is very far away;
- a method named `deadline` on another type in the same body;
- options built by a macro, an alias or a re-export under another name.

An attribute for another lint that also covers an HTTP reply's `status()`
reads as a start, and then needs a mark or a narrower attribute.

Why: KIT-9 in [the crumbkit profile](../../../../profiles/crumbkit.md).
