# Getting started

This tutorial takes a small clap tool to crumbkit in four steps, one page
each. Each step is a `pantry` binary in
[examples/tutorial](../examples/tutorial), which the workspace builds and
tests. A test in that package fails when a block of Rust on these pages
differs from the file that the link before it names, so every block
compiles.

A tool adds the dependencies that the crate README's
[Adding it](../crates/crumbkit/README.md#adding-it) section shows. Step 4
also adds crumbkit-test as a dev-dependency, as
[its README](../crates/crumbkit-test/README.md) shows.

## The starting point

[`start.rs`](../examples/tutorial/src/bin/start.rs) is a plain clap tool.
`pantry jars list` prints the jars in the pantry, and `--shelf` keeps the
jars on one shelf:

```rust
fn main() {
    let cli = Cli::parse();
    match cli.resource {
        Resource::Jars {
            command: JarsCommand::List(args),
        } => {
            for jar in jars() {
                if args.shelf.as_deref().is_none_or(|shelf| jar.shelf == shelf) {
                    println!("{}\t{}\t{}", jar.id, jar.name, jar.shelf);
                }
            }
        }
    }
}
```

## The steps

1. [Parse and finish](tutorial/parse-and-finish.md)
2. [A failure with a code and a recovery](tutorial/failures.md)
3. [A tool record](tutorial/tool-record.md)
4. [Convention tests](tutorial/convention-tests.md)

## Where to go next

- A `show` command that takes many ids returns a [`Batch`], which holds a
  row or a failure for each id ([output docs]).
- The output budget caps the bytes that one run prints ([output budget docs]).
- A command that changes something declares its effects, and takes
  [`DryRun`] and [`Yes`] ([effects docs]).
- The `complete` feature answers a shell's completion request, and its
  `completion install` writes the registration ([completion docs]).
- The crumbkit-usage crate keeps a local log of the shape of each run
  ([usage log docs]).
- crumbkit-test's [README](../crates/crumbkit-test/README.md) lists the
  other checks, such as help sizes, golden help pages, examples and
  recoveries.
- [shelf](../examples/shelf/src/cli.rs) is a fuller tool that uses most of
  crumbkit.

[`Batch`]: ../crates/crumbkit/src/batch.rs
[`DryRun`]: ../crates/crumbkit/src/output/dry_run.rs
[`Yes`]: ../crates/crumbkit/src/output/confirm.rs
[output docs]: behaviour/output/README.md
[effects docs]: behaviour/effects/README.md
[output budget docs]: behaviour/output/budget/README.md
[completion docs]: behaviour/parsing/completion.md
[usage log docs]: behaviour/usage-log/README.md
