# crumbkit-codes

crumbkit-codes holds the types of [crumbkit]'s failure model that compile
without clap: `Failure`, `Error`, `Recovery`, `Then`, `Code`, `Spelling`,
`Call`, `Program`, `Field`, `FieldValue`, `Shown` and `ToolName`, with the
text functions `quote` and `escaped`. A library crate depends on it to
return failures with stable codes and next steps without building a
command-line parser. crumbkit depends on crumbkit-codes and re-exports each
item at its own path, so a tool imports them from crumbkit as before
([ADR-0284]).

## Adding it

```toml
[dependencies]
crumbkit-codes = { version = "0.8", features = ["derive"] }
```

The crate builds serde, `serde_json` and schemars. The `derive` feature adds
`#[derive(Failure)]` and builds crumbkit-derive and syn. The `miette`
feature adds `Failure::diagnostic`. Both are off by default.

## Deriving a failure in a library

The derive writes paths that start with `::crumbkit` unless the type names
another crate. A library that depends on crumbkit-codes and not on crumbkit
names it with `crate = ::crumbkit_codes`:

```rust
use std::fmt;

use crumbkit_codes::{Call, Code, Failure, Recovery};

const NOT_FOUND: Code<'static> = Code::from_spelling("shelf::books::not_found");
const LOCKED: Code<'static> = Code::from_spelling("shelf::store::locked");

#[derive(Debug, Failure)]
#[failure(crate = ::crumbkit_codes)]
pub enum StoreError {
    #[failure(
        code = NOT_FOUND,
        recovery = Recovery::Run(Call::new(&["books", "list"])),
        field(book = *id),
    )]
    NotFound { id: u32 },
    #[failure(code = LOCKED, recovery = Recovery::Retry)]
    Locked,
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the store failed")
    }
}

impl std::error::Error for StoreError {}

assert_eq!(StoreError::Locked.recovery(), Recovery::Retry);
assert_eq!(StoreError::CODES, &[NOT_FOUND, LOCKED]);
```

A `Call` holds only the command's path and arguments. The library does not
know the tool's command tree, so it cannot check the call.

## Using a library's failures in a tool

The tool's own failure type wraps the library's error in a variant marked
`#[failure(forward)]`, and the derive forwards the code, the recovery and
the fields to the library's failure. The tool's `CODES` leaves out the
forwarded codes, so the tool's test of crumbkit-test's twin and recovery
checks passes the library's `CODES` beside its own. crumbkit renders each
library `Call` against the tool's command tree when the failure prints, and
leaves out a call that names a missing or hidden command.

```rust,ignore
#[derive(Debug, crumbkit::Failure)]
pub enum ToolError {
    #[failure(forward)]
    Store(store::StoreError),
}
```

[crumbkit]: https://github.com/crumbkit/crumbkit/blob/main/crates/crumbkit/README.md
[ADR-0284]: https://github.com/crumbkit/crumbkit/blob/main/docs/decisions/api/core/0284-crumbkit-codes-returns-for-library-crates.md
