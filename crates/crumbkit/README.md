# crumbkit

crumbkit provides conventions for Rust command-line tools built on clap, so
that people and agents can drill into a tool one level at a time. A tool keeps
its own clap types and its own `main`, and adopts only the parts it wants.

## Adding it

A tool adds these dependencies:

```toml
[dependencies]
clap = { version = "4", features = ["derive"] }
crumbkit = { version = "0.4", features = ["derive"] }
schemars = { version = "1", features = ["derive"] }
serde = { version = "1", features = ["derive"] }
```

Before 1.0, a minor release may change the API.

## Example

This tool lists books as a table or as JSON, pages them, and prints a
failure with a stable code and a next step:

```rust
use std::fmt;
use std::process::ExitCode;

use clap::Parser;
use crumbkit::Tool;
use crumbkit::{Call, Code, Document, Failure, Listing, Page, Recovery, Row, Step, ViewFlags};
use schemars::JsonSchema;
use serde::Serialize;

#[derive(Serialize, JsonSchema, Row)]
struct Book {
    #[row(column)]
    id: u32,
    #[row(column)]
    title: &'static str,
    author: &'static str,
    #[row(long)]
    year: u16,
}

const BOOKS_LIST: Document<Listing<Book>> =
    Document::new("shelf", "books-list", 1, "One page of the books.");
const UNKNOWN_AUTHOR: Code<'static> = Code::from_spelling("shelf::books::unknown_author");

/// The catalogue has no book by the author the caller named.
#[derive(Debug)]
struct UnknownAuthor(String);

impl fmt::Display for UnknownAuthor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the catalogue has no books by {}", self.0)
    }
}

impl std::error::Error for UnknownAuthor {}

impl Failure for UnknownAuthor {
    fn code(&self) -> Code<'_> {
        UNKNOWN_AUTHOR
    }

    fn recovery(&self) -> Recovery {
        Recovery::Run(Call::new(&[]))
    }
}

/// List the books in a small catalogue.
#[derive(Parser)]
#[command(name = "books")]
struct Cli {
    /// List only the books by this author
    #[arg(long)]
    author: Option<String>,
    #[command(flatten)]
    view: ViewFlags,
    #[command(flatten)]
    page: Page<2>,
}

fn list(cli: &Cli) -> Result<Listing<Book>, UnknownAuthor> {
    let books: Vec<Book> = vec![
        Book { id: 1, title: "Pride and Prejudice", author: "Jane Austen", year: 1813 },
        Book { id: 2, title: "Frankenstein", author: "Mary Shelley", year: 1818 },
        Book { id: 3, title: "Moby-Dick", author: "Herman Melville", year: 1851 },
    ];
    let books: Vec<Book> = books
        .into_iter()
        .filter(|book| cli.author.as_deref().is_none_or(|author| book.author == author))
        .collect();
    if let (Some(author), true) = (&cli.author, books.is_empty()) {
        return Err(UnknownAuthor(author.clone()));
    }
    Ok(Listing::from_all(books, cli.page.limit())
        .described("books")
        .step(Step::new("List one author's books.").call(Call::new(&[]).arg("author"))))
}

fn main() -> ExitCode {
    let parsed = crumbkit::parse::<Cli>(&Tool::new());
    let (cli, run) = match parsed {
        Ok(parsed) => parsed,
        Err(stop) => return stop.exit_code(),
    };
    let result = list(&cli);
    crumbkit::finish(run, BOOKS_LIST, result)
}
```

Enums and rows with a hand-written `Serialize` or other `Row` items write
`impl Row`. The [tutorial] builds a tool step by step, and shelf's
[golden files] show a fuller one.

## Where to read more

The [behaviour docs] describe each part.

- Output: [`Run`], [`finish`], [`Row`], [`Document`], [`Listing`],
  [`Page`], [`Batch`] and [`Prose`].
- Value types of your own: [`Shown`] and [`Elapsed`].
- Failures: [`Failure`], [`Recovery`], [`Code`], [`CodeBuf`],
  [`Spelling`] and [`Error`].
- Parsing and help: [`parse`], [`help`] and [`Call`].
- Listings for agents and lookups: [`commands`], [`schemas`], [`fetch_each`].
- The `miette` feature: [`Failure`]'s `diagnostic` and `miette::Report` into [`Error`].
- Run reports, usage log and tracing: [`events`], [crumbkit-usage], [`trace`].
- Which coding agent runs the tool: [`agent`].
- Handing the terminal to another program: [crumbkit-child].
- The `color` feature: help in clap's styles for a styled [`Sink`].
- The `complete` feature: shell completion through `crumbkit::complete`,
  which a minor release may change.
- Tests that check a tool against these conventions: [crumbkit-test].
- The `interrupt` feature: `crumbkit::interrupt`, which stops a batch on Ctrl-C.
- The `derive` feature: `#[derive(Failure)]` and `#[derive(Row)]`
  ([crumbkit-derive]).

Licensed under Apache-2.0 or MIT, at your option.

[tutorial]: ../../docs/tutorial.md
[golden files]: ../../examples/shelf/tests/golden
[`Run`]: src/output.rs
[`finish`]: src/output.rs
[`Row`]: src/row.rs
[`Document`]: src/document.rs
[`Listing`]: src/listing.rs
[`Page`]: src/page.rs
[`Batch`]: src/batch.rs
[`Prose`]: src/prose.rs
[`Shown`]: src/shown.rs
[`Elapsed`]: src/elapsed.rs
[`Failure`]: src/failure.rs
[`Recovery`]: src/failure.rs
[`Code`]: src/code.rs
[`CodeBuf`]: src/code/runtime.rs
[`Spelling`]: src/code.rs
[`Error`]: src/failure.rs
[`parse`]: src/parse.rs
[`Sink`]: src/sink.rs
[`help`]: src/help.rs
[`Call`]: src/call.rs
[`commands`]: src/commands.rs
[`schemas`]: src/schemas.rs
[`fetch_each`]: src/fetch.rs
[`events`]: src/events.rs
[crumbkit-usage]: ../crumbkit-usage/README.md
[crumbkit-child]: ../crumbkit-child/README.md
[`trace`]: src/trace.rs
[`agent`]: src/agent.rs
[crumbkit-test]: ../crumbkit-test/README.md
[crumbkit-derive]: ../crumbkit-derive/README.md
[behaviour docs]: ../../docs/behaviour/README.md
