//! Tests for the word that `Row::empty_cell` gives the empty cells of a
//! stream's column (ADR-0318).

use std::ops::ControlFlow;
use std::process::ExitCode;

use schemars::JsonSchema;
use serde::Serialize;

use super::parse;
use crate::{Document, Error, Row, Sink, Stream, stream_to};

/// A visit to a nest box, with the birds that were in it.
#[derive(Serialize, JsonSchema)]
struct Visit {
    /// The nest box.
    nest: &'static str,
    /// The birds in the nest box, or null when nobody could look.
    birds: Option<Vec<&'static str>>,
}

impl Row for Visit {
    const COLUMNS: &'static [&'static str] = &["nest", "birds"];

    fn empty_cell(column: &str) -> Option<&'static str> {
        (column == "birds").then_some("nobody")
    }
}

const VISITS: Document<Stream<Visit>> =
    Document::new("birds", "visits-watch", 1, "Each visit as it happens.");

#[test]
fn a_stream_s_text_shows_the_word_of_an_empty_list_and_a_dash_for_null() {
    let mut out = Vec::new();
    let mut err = Vec::new();
    let mut sink = Sink::new(&mut out, &mut err);
    let mut streaming = stream_to(&mut sink, parse(&[]), VISITS).unwrap();
    for birds in [Some(vec!["robin", "wren"]), Some(Vec::new()), None] {
        let visit = Visit { nest: "oak", birds };
        assert_eq!(streaming.item(&visit), ControlFlow::Continue(()));
    }
    let code = streaming.end(Ok::<(), Error>(()));

    assert_eq!(code, ExitCode::SUCCESS);
    assert_eq!(
        String::from_utf8(out).unwrap(),
        "NEST  BIRDS\noak   robin, wren\noak   nobody\noak   -\n"
    );
}
