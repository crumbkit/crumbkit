# crumbkit-value

crumbkit-value writes the conversions of a text type that only a check
builds, such as a name of lowercase letters and hyphens. The caller defines
the type, its derives, its serde attributes, its check and its error, and
[`text_type!`] writes the impls, so each type's error text stays the
caller's own ([ADR-0298]).

The macro writes `as_str`, `TryFrom<String>`, `TryFrom<&str>`, `FromStr`,
`From<Type> for String` and `Display`. Every way in runs the check. The
crate depends on no other crate.

## Adding it

```toml
[dependencies]
crumbkit-value = "0.9"
```

## Example

```rust
use std::fmt;

/// A slug: one or more lowercase ASCII letters and hyphens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Slug(String);

/// Text that is not a slug.
#[derive(Debug, PartialEq, Eq)]
pub struct BadSlug(String);

impl fmt::Display for BadSlug {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{:?} is not a slug", self.0)
    }
}

fn check(text: &str) -> Result<(), BadSlug> {
    let valid = !text.is_empty()
        && text.bytes().all(|byte| byte.is_ascii_lowercase() || byte == b'-');
    if valid { Ok(()) } else { Err(BadSlug(text.to_owned())) }
}

crumbkit_value::text_type!(pub Slug, BadSlug, check);

let slug: Result<Slug, BadSlug> = "reading-list".parse();
assert_eq!(slug.as_ref().map(Slug::as_str), Ok("reading-list"));
assert_eq!(Slug::try_from("Reading"), Err(BadSlug("Reading".to_owned())));
```

[ADR-0298]: https://github.com/crumbkit/crumbkit/blob/main/docs/decisions/api/values/0298-the-value-crate.md
