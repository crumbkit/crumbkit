# 2. A failure with a code and a recovery

This is step 2 of [Getting started](../tutorial.md).

In [`step_2.rs`](../../examples/tutorial/src/bin/step_2.rs), a shelf without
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

Next: [3. A tool record](tool-record.md).

[ADR-0001]: ../decisions/api/failures/0001-error-model.md
