//! Tests for a stream whose row type names its text columns (ADR-0313).

use std::ops::ControlFlow;

use schemars::JsonSchema;
use serde::Serialize;

use super::{Streamed, parse};
use crate::{Document, Error, Row, Sink, Stream, stream_to};

/// A sighting whose text shows the bird, and whose JSON also holds the
/// sighting's number.
#[derive(Serialize, JsonSchema)]
struct Seen {
    /// The sighting's number.
    number: u32,
    /// The bird that was seen.
    bird: &'static str,
    /// Where the bird was seen.
    place: &'static str,
}

impl Row for Seen {
    const COLUMNS: &'static [&'static str] = &["number", "bird"];
    const LONG_COLUMNS: &'static [&'static str] = &["place"];
    const TEXT_COLUMNS: &'static [&'static str] = &["bird"];
}

const SEEN: Document<Stream<Seen>> =
    Document::new("birds", "seen-watch", 1, "Each sighting as it arrives.");

/// Streams one robin with `flags` and ends without a failure.
fn run(flags: &[&str]) -> Streamed {
    let output = parse(flags);
    let mut out = Vec::new();
    let mut err = Vec::new();
    let mut sink = Sink::new(&mut out, &mut err);
    let code = match stream_to(&mut sink, output, SEEN) {
        Ok(mut streaming) => {
            let robin = Seen {
                number: 7,
                bird: "robin",
                place: "garden",
            };
            assert_eq!(streaming.item(&robin), ControlFlow::Continue(()));
            streaming.end(Ok::<(), Error>(()))
        }
        Err(code) => code,
    };
    Streamed {
        code,
        out: String::from_utf8(out).unwrap(),
        err: String::from_utf8(err).unwrap(),
    }
}

#[test]
fn a_stream_s_text_prints_the_text_columns_and_long_adds_the_others() {
    assert_eq!(run(&[]).out, "BIRD\nrobin\n");
    assert_eq!(
        run(&["--long"]).out,
        "BIRD  NUMBER  PLACE\nrobin  7       garden\n"
    );
}

#[test]
fn a_stream_s_json_lines_hold_the_compact_columns_whatever_the_text_columns_are() {
    let streamed = run(&["--json"]);

    assert!(streamed.out.contains("\"number\":7"), "{}", streamed.out);
    assert!(!streamed.out.contains("place"), "{}", streamed.out);
}
