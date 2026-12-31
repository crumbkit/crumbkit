# ADR-0324. The query crate

- Date: 2026-12-31
- Status: accepted

## Context

Two public crumbverse repositories parse one search syntax of words,
quoted phrases, field filters, comma lists and a leading minus. One wrote
the parser and a case file of inputs with their parts, canonical text,
error codes and spans. The other keeps a copy of both, with a test that
fails when its copy of the case file differs from the commit it was taken
from. The two parsers differ only in their filters, the sentences of a few
errors and the codes of each tool's own checks after parsing.

## Decision

- A new published crate, crumbkit-query, holds the parser, the parsed
  types and the case file. It depends on serde, which writes the parts'
  JSON, and strsim, which clap already builds, and on no other crumbkit
  crate. It shares the workspace version (ADR-0012).
- The parsed types are generic over the tool's filters. A tool implements
  the trait `Fields` with `ALL`, `name()` and `named()`, which by default
  finds a name in `ALL` in any ASCII case. A provided method `needs()`
  gives the hint of an empty value's error, so each tool keeps its own
  sentence, and returns `None` by default.
- A field's JSON is its name, so the case file and each tool's search
  answer keep their layout.
- `ErrorCode` has the parser's six codes and `Tool(&'static str)` for the
  code of a tool's own check, such as a value that names nobody, so one
  list of errors holds both. Its JSON is the code's spelling.
- An unknown filter's sentence lists the tool's filters from `ALL`, and
  names the filters that later versions of the syntax add as not there
  yet.
- The case file ships in the crate, and the constant `CASES` gives its
  text, so a tool's tests read the one copy. The crate's tests pass every
  case with a two-filter `Fields` of their own.

## Consequences

Each tool deletes its copy of the parser, and the second tool deletes its
copied case file and the pin test. A change to the syntax is one crumbkit
release, which both tools take. The first version is published by hand,
because crates.io sets up trusted publishing only for a crate that exists.

Considered: one fixed field enum with every tool's filters, which would
let one tool's filter parse in another; a tool-wide error type as an
associated type of `Fields`, which every error then carries as a type
parameter; keeping the hand-written edit distance, which strsim already
gives without a new crate in the lock file; error sentences with no tool
hint, which would lose the examples each tool gives today.
