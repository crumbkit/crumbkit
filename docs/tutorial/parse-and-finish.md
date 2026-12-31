# 1. Parse and finish

This is step 1 of [Getting started](../tutorial.md).

In [`step_1.rs`](../../examples/tutorial/src/bin/step_1.rs), the handler
returns its rows, and crumbkit prints them as a table or as JSON. A row
type derives `Serialize`, `JsonSchema` and `Row`, and `#[row(column)]`
marks each field that the table and `--json` show. A `Document` names the
JSON document that the command prints:

```rust
#[derive(Serialize, JsonSchema, Row)]
struct Jar {
    /// The jar's id.
    #[row(column)]
    id: u32,
    /// What the jar holds.
    #[row(column)]
    name: &'static str,
    /// The shelf the jar stands on.
    #[row(column)]
    shelf: &'static str,
}

/// The document that `pantry jars list` prints.
const JARS_LIST: Document<Listing<Jar>> = Document::new(
    "pantry",
    "jars-list",
    1,
    "One page of the jars in the pantry.",
);
```

Choose the columns for the reader who wants to know what to do next: what the
row is, what state it is in, and what to open or run. A table of up to 80
columns fits most terminals. Mark a field that only some readers want
`#[row(long)]`, which moves it to `--long`. Mark the fields that the text
shows `#[row(text)]` when `--json` holds more of them
([text columns](../behaviour/output/text-columns/README.md)). Mark a list whose
emptiness is the answer `#[row(column, empty = "none")]`
([cells](../behaviour/output/cells/README.md)). Mark the field that
says what is wrong `#[row(problem)]`, and the command then exits with 1 when a
row has one.

The root flattens `ViewFlags`, which adds `--json`, `--fields`, `--long` and
`--full`. The list command flattens `Page`, which adds `--limit` and
`--all`:

```rust
struct JarsList {
    /// List only the jars on this shelf
    #[arg(long)]
    shelf: Option<String>,

    /// How many jars to print.
    #[command(flatten)]
    page: Page<20>,
}
```

The handler returns a `Listing`, which holds one page of rows and the
number of rows that match:

```rust
fn list(args: &JarsList) -> Listing<Jar> {
    let jars = jars()
        .into_iter()
        .filter(|jar| args.shelf.as_deref().is_none_or(|shelf| jar.shelf == shelf))
        .collect();
    args.page.first_of(jars).described("jars")
}
```

`main` calls `crumbkit::parse` in place of `Cli::parse`. `parse` prints help
and refusals itself and returns a `Stop` with the exit code, so `main`
returns that code. On success `parse` returns the parsed `Cli` and a
`Run` that holds the command tree that `parse` built, and `finish` prints
the result through that `Run` and returns the exit code:

```rust
fn main() -> ExitCode {
    let parsed = crumbkit::parse::<Cli>(&Tool::new());
    let (cli, run) = match parsed {
        Ok(parsed) => parsed,
        Err(stop) => return stop.exit_code(),
    };
    match cli.resource {
        Resource::Jars {
            command: JarsCommand::List(args),
        } => {
            let result: Result<_, crumbkit::Error> = Ok(list(&args));
            crumbkit::finish(run, JARS_LIST, result)
        }
    }
}
```

`pantry jars list --limit 2` now ends with the count line
``2 of 3 jars; `pantry jars list --all` prints every one`` on standard error.
[ADR-0015] says why a tool keeps its own `main`, and the [output docs]
describe how a result prints.

Next: [2. A failure with a code and a recovery](failures.md).

[ADR-0015]: ../decisions/api/adoption/0015-lightweight-adoption.md
[output docs]: ../behaviour/output/README.md
