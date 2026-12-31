# crumbkit-query

crumbkit-query parses a search that a person types into a [`Query`], and a
query's `Display` prints its canonical text. Two tools that share the
syntax share one parser and one case file ([ADR-0324]).

The syntax has plain words, quoted phrases, filters such as `type:markdown`,
a comma inside a filter's value meaning any of, and a leading minus that
excludes a part. A space between parts means that all of them must match.
A search holds at most [`MAX_CHARS`] characters, counted in Unicode scalar
values, and a longer one is refused with one error.

- A tool names its filters by implementing [`Fields`] on a fieldless enum:
  `ALL`, `name()` and, if it wants a hint on an empty value, `needs()`.
- [`parse`] returns the query, or every error in the text and no query, so
  nothing runs for a search with an error. Each [`QueryError`] has a stable
  [`ErrorCode`], the span it covers and one sentence that says how to fix
  it. A tool's own check after parsing gives `ErrorCode::Tool` with its
  own code.
- Spans count Unicode scalar values from 0, with an exclusive end, so a
  parser in another language counts them alike.
- `cases/search-cases.json` holds the inputs that every parser of the
  syntax must agree on: each input's parts and canonical text, or its error
  codes and spans. [`CASES`] gives its text, for a tool's tests.

The crate depends on serde and strsim, and on no other crumbkit crate.

## Adding it

```toml
[dependencies]
crumbkit-query = "0.11"
```

## Example

```rust
use crumbkit_query::{Fields, Query, Term, parse};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Field {
    Type,
    From,
}

impl Fields for Field {
    const ALL: &'static [Self] = &[Self::Type, Self::From];

    fn name(self) -> &'static str {
        match self {
            Self::Type => "type",
            Self::From => "from",
        }
    }
}

let query: Query<Field> = parse("budget -TYPE:html").unwrap();
assert_eq!(query.to_string(), "budget -type:html");
assert!(matches!(
    query.parts()[1].term,
    Term::Filter { field: Field::Type, .. }
));

let errors = parse::<Field>("form:ana").unwrap_err();
assert_eq!(errors[0].code.text(), "unknown_field");
assert_eq!(
    errors[0].message,
    "There is no filter called form; did you mean from?"
);
```

[ADR-0324]: https://github.com/crumbkit/crumbkit/blob/main/docs/decisions/api/queries/0324-the-query-crate.md
