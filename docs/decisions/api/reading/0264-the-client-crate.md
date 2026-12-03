# ADR-0264. The client crate

- Date: 2026-12-03
- Status: accepted

## Context

crumbkit's `Document<T>` only serialises, so a tool that reads another
crumbkit tool's `--json` output wrote its own reader. Seven hand-written
readers of the failure document existed across Board, hangar, flightdeck
and board-app, and several turned an absent field into zero or an empty
string. Board's board-types held the most complete Rust reader of the
failure document, and other tools could not use it without depending on
Board. A design study of 3 December 2026 compared five designs, and an
adversarial pass traced 32 absent, null and mistyped inputs through the
chosen one.

## Decision

- A new published crate, crumbkit-client, holds the reading side of
  crumbkit's documents. Its default build depends on serde alone and on no
  other crumbkit crate, so board-types can re-export its failure types and
  stay buildable with serde and this crate. It shares the workspace version
  (ADR-0012).
- The failure types move from board-types with their fields, field types
  and derives unchanged. Their readers refuse what the failure schema
  forbids: a known recovery kind with a missing or wrongly typed field, an
  `after` recovery whose `then` the schema does not allow, a label line or
  column of 0, and `null` in an optional field. A recovery of a kind the
  crate does not know reads as `Other` and keeps every field, and
  `FieldValue` gains a `Decimal` variant so that a number with a fraction
  in such a recovery still reads.
- `Reported<T>` (absent, null or a value) and `Nullable<T>` (null or a
  value) have no `Deserialize` impl, no conversion to `Option` and no
  defaulting method. A field reads them only through the crate's
  deserialisers, and `Nullable<T>` has no `Default`, so
  `#[serde(default)]` on a required nullable field fails to compile.
- The `envelope` feature reads a document's top-level keys as raw JSON,
  checks `schema` before `data`, and refuses a key of another envelope
  shape than the reader declared. `read`, `read_failure` and `read_bare`
  map standard output and an exit into a reading or a `ToolError`. The
  `run` feature adds `run_tool` on crumbkit-process, which keeps 16 MiB of
  standard output and 64 KiB of standard error and stops the tool with
  SIGTERM and SIGKILL one second later.
- `SchemaId::new` repeats crumbkit's id rules, because the crate depends
  on no other crumbkit crate. A test checks that both copies accept the
  same ids.
- crumbkit-test gains an off-by-default `contracts` feature with
  `check_reader_fixture`, which validates a reader's fixture against a
  producer schema pinned at a version and probes the reader with deleted,
  zeroed, nulled and unknown keys, and `check_vectors`. The feature depends
  on jsonschema with a range that admits 0.58.5 and 0.61.2, so Board and
  flightdeck adopt it without moving their own pins. `deny.toml` allows
  the two licences, two duplicates and seven build-file paths that
  jsonschema brings, each with its reason.

## Consequences

A reader that matched on a lenient board-types reading now gets an error
for off-schema input. A new known recovery kind is a breaking release of
crumbkit-client, because `Recovery` is exhaustive. Rust cannot stop a
reader that writes `Absent => 0` in a `match`; review and the contract
probes catch it. The first version of the crate needs a publish by hand,
because crates.io trusted publishing cannot publish a crate's first
version (ADR-0012).

Considered: plain `Option` fields for `total`, `cut` and `failures`, which
merge absent and null; `#[non_exhaustive]` on the moved types, which breaks
board-cli's struct literals; an `impl Data for Failure` in board-types,
which the orphan rule refuses; a `Recovery::Other` that drops values it
cannot read; a crate that depends on crumbkit, which board-types could not
build with serde alone.
