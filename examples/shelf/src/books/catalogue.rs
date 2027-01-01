//! The books that shelf serves, with shelf's own value type, the number of
//! pages in a book, and the reading time that the catalogue derives from it.

use std::fmt;

use crumbkit::Shown;
use crumbkit::schemars::{JsonSchema, Schema, SchemaGenerator};
use crumbkit::serde::Serializer;

use super::{Book, Form};

#[cfg(test)]
mod tests;

/// A number of pages, which reads `432 pages` in text and is the number
/// `432` in JSON, so a program reading `--json` compares it as a number.
///
/// It is shelf's worked example of a value type of its own (ADR-0147): the
/// `Display` is the text form, `Shown::json` and `Shown::schema` give the
/// JSON form, and `crumbkit::shown!` writes `Serialize` and `JsonSchema`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Pages(pub(crate) u32);

impl fmt::Display for Pages {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} pages", self.0)
    }
}

impl Shown for Pages {
    fn json<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_u32(self.0)
    }

    fn schema(generator: &mut SchemaGenerator) -> Schema {
        u32::json_schema(generator)
    }
}

crumbkit::shown!(Pages);

/// The catalogue that shelf serves. Every book in it is in the public domain.
pub(super) const CATALOGUE: [Book; 6] = [
    Book {
        id: 1,
        title: "Pride and Prejudice",
        author: "Jane Austen",
        year: 1813,
        form: Form::Novel,
        pages: Pages(432),
        reading_minutes: 432 * 2,
    },
    Book {
        id: 2,
        title: "Frankenstein",
        author: "Mary Shelley",
        year: 1818,
        form: Form::Novel,
        pages: Pages(280),
        reading_minutes: 280 * 2,
    },
    Book {
        id: 3,
        title: "Moby-Dick",
        author: "Herman Melville",
        year: 1851,
        form: Form::Novel,
        pages: Pages(635),
        reading_minutes: 635 * 2,
    },
    Book {
        id: 4,
        title: "Great Expectations",
        author: "Charles Dickens",
        year: 1861,
        form: Form::Novel,
        pages: Pages(544),
        reading_minutes: 544 * 2,
    },
    Book {
        id: 5,
        title: "Middlemarch",
        author: "George Eliot",
        year: 1871,
        form: Form::Novel,
        pages: Pages(880),
        reading_minutes: 880 * 2,
    },
    Book {
        id: 6,
        title: "The Adventures of Sherlock Holmes",
        author: "Arthur Conan Doyle",
        year: 1892,
        form: Form::ShortStories,
        pages: Pages(307),
        reading_minutes: 307 * 2,
    },
];
