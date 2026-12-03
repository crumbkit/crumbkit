# crumbkit-client

crumbkit-client reads another crumbkit tool's `--json` output into typed
results. It checks a document's `schema` before it reads `data`, tells a
command's document apart from the tool's `<tool>/failure/v1` document,
and keeps an absent field apart from a `null` one, so a reader cannot turn
either into zero or empty by accident. The default build depends on serde
alone and on no other crumbkit crate.

## Adding it

```toml
[dependencies]
crumbkit-client = { version = "0.6", features = ["run"] }
```

| Feature | Adds |
| --- | --- |
| none | [`Failure`], [`Recovery`] and the other failure types, [`Reported`], [`Nullable`] and the field readers in [`reported`] |
| `envelope` | `serde_json`, [`Data`], [`Envelope`], [`Answer`], [`read`], [`read_failure`] and [`read_bare`] |
| `run` | `envelope`, crumbkit-process and [`run_tool`] |

## Example

A reader declares the `data` of the document it expects, with its id and
its envelope shape, and reads what the tool printed:

```rust
use crumbkit_client::reported::{self, Reported};
use crumbkit_client::{Data, Exit, Listing, SchemaId, ToolError, read};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(transparent)]
struct Projects(Vec<Project>);

#[derive(Debug, Deserialize)]
struct Project {
    name: String,
    #[serde(default, deserialize_with = "reported::optional")]
    tasks_open: Reported<u32>,
}

impl Data for Projects {
    const SCHEMA: SchemaId = SchemaId::new("deck", "projects-list", 1);
    type Extras = Listing;
}

let stdout = br#"{"schema":"deck/projects-list/v1","data":[{"name":"a"}],"truncated":false}"#;
let answered = read::<Projects>(Exit::Code(0), stdout, b"").unwrap();
assert_eq!(answered.envelope.data.0[0].name, "a");
assert_eq!(answered.envelope.data.0[0].tasks_open, Reported::Absent);

let failed = br#"{"schema":"deck/failure/v1","code":"deck::projects::gone","message":"m","recovery":{"kind":"retry"}}"#;
match read::<Projects>(Exit::Code(2), failed, b"") {
    Err(ToolError::Failed { failure, .. }) => assert_eq!(failure.code, "deck::projects::gone"),
    other => panic!("{other:?}"),
}
```

[`run_tool`] runs the tool through crumbkit-process with a deadline and
reads its output the same way.

## What it promises

- A missing, `null` or different `schema` is an error, and so is a key of
  another envelope shape than the reader declared.
- A field the producer's schema makes optional reads as `Absent` when the
  key is missing. [`Reported`] and [`Nullable`] have no conversion to
  `Option` and no default value.
- The failure readers refuse what the failure schema forbids, such as a
  recovery of a known kind without its fields, and keep a recovery of a
  kind they do not know whole.

The `vectors/failure` directory holds failure documents with the reading
each one gives, for readers in other languages to test against.
crumbkit-test's `contracts` feature checks a reader's fixtures against a
producer's schema.

The [reading docs] describe the readers in full, and [ADR-0264] gives the
reasons.

[`Failure`]: https://github.com/crumbkit/crumbkit/blob/main/crates/crumbkit-client/src/failure.rs
[`Recovery`]: https://github.com/crumbkit/crumbkit/blob/main/crates/crumbkit-client/src/failure/recovery.rs
[`Reported`]: https://github.com/crumbkit/crumbkit/blob/main/crates/crumbkit-client/src/reported.rs
[`Nullable`]: https://github.com/crumbkit/crumbkit/blob/main/crates/crumbkit-client/src/reported.rs
[`reported`]: https://github.com/crumbkit/crumbkit/blob/main/crates/crumbkit-client/src/reported.rs
[`Data`]: https://github.com/crumbkit/crumbkit/blob/main/crates/crumbkit-client/src/envelope.rs
[`Envelope`]: https://github.com/crumbkit/crumbkit/blob/main/crates/crumbkit-client/src/envelope.rs
[`Answer`]: https://github.com/crumbkit/crumbkit/blob/main/crates/crumbkit-client/src/envelope.rs
[`read`]: https://github.com/crumbkit/crumbkit/blob/main/crates/crumbkit-client/src/read.rs
[`read_failure`]: https://github.com/crumbkit/crumbkit/blob/main/crates/crumbkit-client/src/read.rs
[`read_bare`]: https://github.com/crumbkit/crumbkit/blob/main/crates/crumbkit-client/src/read.rs
[`run_tool`]: https://github.com/crumbkit/crumbkit/blob/main/crates/crumbkit-client/src/run.rs
[reading docs]: https://github.com/crumbkit/crumbkit/blob/main/docs/behaviour/reading/README.md
[ADR-0264]: https://github.com/crumbkit/crumbkit/blob/main/docs/decisions/api/reading/0264-the-client-crate.md
