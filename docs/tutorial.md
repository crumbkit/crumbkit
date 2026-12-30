# Getting started

This page takes a small clap tool to crumbkit in four steps. Each step is a
`pantry` binary in [examples/tutorial](../examples/tutorial), which the
workspace builds and tests. A test in that package fails when a block of
Rust on this page differs from the file that the link before it names, so
every block here compiles.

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

## 1. Parse and finish

In [`step_1.rs`](../examples/tutorial/src/bin/step_1.rs), the handler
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
([text columns](behaviour/output/text-columns/README.md)). Mark a list whose
emptiness is the answer `#[row(column, empty = "none")]`
([cells](behaviour/output/cells/README.md)). Mark the field that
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

## 2. A failure with a code and a recovery

In [`step_2.rs`](../examples/tutorial/src/bin/step_2.rs), a shelf without
jars is a failure. The failure type implements `Failure` beside
`std::error::Error`. Its `Code` is stable, so a caller can match on it, and
its `Recovery` names the command to run next:

```rust
/// The code of a shelf that holds no jar.
const SHELF_NOT_FOUND: Code<'static> = Code::from_spelling("pantry::shelves::not_found");

/// No jar stands on the shelf that the caller named.
#[derive(Debug)]
struct ShelfNotFound(String);

impl fmt::Display for ShelfNotFound {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "no jar stands on the shelf {}", self.0)
    }
}

impl std::error::Error for ShelfNotFound {}

impl Failure for ShelfNotFound {
    fn code(&self) -> Code<'_> {
        SHELF_NOT_FOUND
    }

    fn recovery(&self) -> Recovery {
        Recovery::Run(Call::new(&["jars", "list"]))
    }
}
```

The handler returns the failure, and `main` passes its result to `finish`
unchanged:

```rust
fn list(args: &JarsList) -> Result<Listing<Jar>, ShelfNotFound> {
    let jars: Vec<Jar> = jars()
        .into_iter()
        .filter(|jar| args.shelf.as_deref().is_none_or(|shelf| jar.shelf == shelf))
        .collect();
    if let (Some(shelf), true) = (&args.shelf, jars.is_empty()) {
        return Err(ShelfNotFound(shelf.clone()));
    }
    Ok(args.page.first_of(jars).described("jars"))
}
```

`pantry jars list --shelf middle` exits with 1 and prints the error, a `help:`
line that tells the caller to run `pantry jars list`, and the code
`pantry::shelves::not_found`. The code joins its segments with `::`. With
`--json`, it prints the failure as a JSON document. [ADR-0001] says why every
failure carries a code and a next step.

## 3. A tool record

In [`step_3/main.rs`](../examples/tutorial/src/bin/step_3/main.rs), a
`Tool` gives `jars list` a leaf: examples for its help page, its effects,
and the document it prints:

```rust
const TOOL: Tool = Tool::new().help(
    Help::new().leaves(&[Leaf::new(&["jars", "list"])
        .examples(&[
            Example::new(&[], "Print the first page of jars"),
            Example::new(&["--shelf", "top"], "Print the jars on the top shelf"),
        ])
        .effects(Effects::read_only())
        .document(JARS_LIST)]),
);
```

`main` passes the tool record to `parse` in place of `Tool::new()`:

```rust
    let parsed = crumbkit::parse::<Cli>(&TOOL);
```

`pantry jars list -h` now lists the examples and the line
`Effects: read-only, closed-world.`, and `--help` describes each column
with its field's doc comment. The [examples docs] cover examples and
columns, and the [effects docs] cover effects. A tool record also takes goal
headings and help topics ([help docs]).

## 4. Convention tests

The step 3 file declares a test module:

```rust
#[cfg(test)]
mod tests;
```

[`step_3/tests.rs`](../examples/tutorial/src/bin/step_3/tests.rs) calls
crumbkit-test's checks from ordinary tests. Each check walks the command
tree and fails with every problem it finds. `Pages::rendered(&TOOL)` gives
the names and grammar checks pantry's tool record:

```rust
#[test]
fn every_command_and_argument_has_one_name() {
    crumbkit_test::check_names(&Cli::command(), Pages::rendered(&TOOL), ALLOW);
}

#[test]
fn every_command_is_a_resource_followed_by_a_verb() {
    crumbkit_test::check_grammar(&Cli::command(), Pages::rendered(&TOOL), &[], ALLOW);
}
```

The file also runs `check_effects`, `check_listings` and `check_help`. With no
opt-outs, `check_names` fails, because help shows the visible alias `ls` as a
second name for `jars list`. pantry could make the alias hidden, which passes
the check and keeps `ls` working. pantry keeps it visible, and opts out of the
rule for that command with a reason:

```rust
const ALLOW: &[Allow] = &[Allow::new(
    Rule::OneName,
    "jars list",
    "Help has shown `ls` since the first release, and people type it.",
)];
```

Every check that takes opt-outs reads the same list. A check fails on an
opt-out that names no command or excuses no problem, so an opt-out goes
away when its command does. `check_opt_outs` writes each opt-out with its
reason and its cost to an agent into a golden file. The [opt-outs docs]
describe opt-outs, and [ADR-0025] records why the checks exist.

pantry has no command directly under its root. A command without subcommands
there, such as `pantry restock`, fails `check_grammar`, because every command
has the form `pantry <resource> <verb>`. A tool that keeps such commands at its
root on purpose declares them once, with one reason, on its tool record:
`Tool::new().help(Help::new().root_verbs(&["restock"], "..."))`. `check_grammar`
then passes them, and root help lists them under a `Verbs` heading. A tool that
wants its root help unchanged declares them in its opt-outs with
`Allow::root_verbs` instead ([root verbs docs]).

pantry calls each check by hand here, so that each one is visible. A tool that
runs the whole set declares one `Suite` constant with the inputs of the checks
and calls `crumbkit_test::conventions!(SUITE)`, which writes one test for each
check. A check that crumbkit-test adds later then reaches the tool with no edit.
A check whose input the suite does not set fails and names the input, so the
tool sets it or skips the check with `.skip(Check::CommandReference, "the reason")`.
[shelf's convention tests](../examples/shelf/tests/conventions.rs) show a whole
suite, and the [checks docs] describe its inputs.

## Where to go next

- A `show` command that takes many ids returns a [`Batch`], which holds a
  row or a failure for each id, and [`fetch_each`] runs the lookups
  ([output docs]).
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
[`fetch_each`]: ../crates/crumbkit/src/fetch.rs
[`DryRun`]: ../crates/crumbkit/src/output/dry_run.rs
[`Yes`]: ../crates/crumbkit/src/output/confirm.rs
[ADR-0001]: decisions/api/failures/0001-error-model.md
[ADR-0015]: decisions/api/adoption/0015-lightweight-adoption.md
[ADR-0025]: decisions/api/help/checks/0025-help-checks.md
[output docs]: behaviour/output/README.md
[examples docs]: behaviour/help/examples.md
[effects docs]: behaviour/effects/README.md
[help docs]: behaviour/help/README.md
[opt-outs docs]: behaviour/adoption/opt-outs.md
[checks docs]: behaviour/checks/README.md
[root verbs docs]: behaviour/adoption/declarations.md#root-verbs
[output budget docs]: behaviour/output/budget/README.md
[completion docs]: behaviour/parsing/completion.md
[usage log docs]: behaviour/usage-log/README.md
