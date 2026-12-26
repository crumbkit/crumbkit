use std::fmt;
use std::str::FromStr;

/// A slug: one or more lowercase ASCII letters and hyphens.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "String", into = "String")]
struct Slug(String);

/// Text that is not a slug, which keeps the text it refused.
#[derive(Debug, PartialEq, Eq)]
struct BadSlug {
    text: String,
}

impl fmt::Display for BadSlug {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{:?} is not a slug", self.text)
    }
}

fn check_slug(text: &str) -> Result<(), BadSlug> {
    if !text.is_empty()
        && text
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte == b'-')
    {
        Ok(())
    } else {
        Err(BadSlug {
            text: text.to_owned(),
        })
    }
}

crate::text_type!(Slug, BadSlug, check_slug);

/// A label type defined in a module of its own, so the tests call its
/// `as_str` from outside that module, which only the visibility written
/// before the type's name allows.
mod labels {
    /// A label of at most four bytes, whose check is a closure and whose
    /// text accessor is visible to the crate.
    #[derive(Debug, PartialEq, Eq)]
    pub(crate) struct Label(String);

    crate::text_type!(pub(crate) Label, &'static str, |text| {
        if text.len() <= 4 {
            Ok(())
        } else {
            Err("a label holds at most four bytes")
        }
    });
}

use labels::Label;

fn refused(text: &str) -> BadSlug {
    BadSlug {
        text: text.to_owned(),
    }
}

#[test]
fn every_entry_path_accepts_text_that_passes_the_check() {
    let owned = Slug::try_from(String::from("reading-list")).unwrap();
    let borrowed = Slug::try_from("reading-list").unwrap();
    let parsed = Slug::from_str("reading-list").unwrap();
    assert_eq!(owned.as_str(), "reading-list");
    assert_eq!(borrowed, owned);
    assert_eq!(parsed, owned);
}

#[test]
fn every_entry_path_refuses_text_with_the_checks_own_error() {
    for text in ["", "Reading", "reading list", "é", "a\0b"] {
        assert_eq!(Slug::try_from(text.to_owned()), Err(refused(text)));
        assert_eq!(Slug::try_from(text), Err(refused(text)));
        assert_eq!(text.parse::<Slug>(), Err(refused(text)));
    }
}

#[test]
fn a_value_gives_back_its_text_and_displays_as_it() {
    let slug = Slug::try_from("books").unwrap();
    assert_eq!(slug.to_string(), "books");
    assert_eq!(format!("[{slug}]"), "[books]");
    assert_eq!(String::from(slug), "books");
}

#[test]
fn a_closure_can_check_and_the_accessor_takes_the_given_visibility() {
    assert_eq!(Label::try_from("abcd").unwrap().as_str(), "abcd");
    assert_eq!(
        Label::try_from("abcde"),
        Err("a label holds at most four bytes")
    );
}

#[test]
fn json_reads_a_value_through_the_check_and_writes_its_text() {
    let slug: Slug = serde_json::from_str("\"books\"").unwrap();
    assert_eq!(slug.as_str(), "books");
    assert_eq!(serde_json::to_string(&slug).unwrap(), "\"books\"");
    let error = serde_json::from_str::<Slug>("\"Books\"").unwrap_err();
    assert!(
        error.to_string().starts_with("\"Books\" is not a slug"),
        "{error}"
    );
}
