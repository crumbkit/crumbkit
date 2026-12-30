//! Tests for a map in a cell of the text, beside its JSON (ADR-0320).

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::Serialize;

use super::finish_with;
use crate::{Bytes, Document, Row};

/// The size of a cover, whose fields are not in the order of their names.
#[derive(Serialize, JsonSchema)]
struct Size {
    /// The width in pixels.
    width: u32,
    /// The height in pixels.
    height: u32,
}

/// A cover with an object of each kind.
#[derive(Serialize, JsonSchema)]
struct Cover {
    /// The cover's labels.
    labels: BTreeMap<&'static str, &'static str>,
    /// The cover's size.
    size: Size,
    /// The start of the cover's file.
    head: Bytes,
}

impl Row for Cover {
    const COLUMNS: &'static [&'static str] = &["labels", "size", "head"];
}

const COVERS: Document<Vec<Cover>> = Document::new("tool", "covers", 1, "The test rows.");

/// Returns a cover whose labels are `labels`.
fn cover(labels: &[(&'static str, &'static str)]) -> Cover {
    Cover {
        labels: labels.iter().copied().collect(),
        size: Size {
            width: 600,
            height: 800,
        },
        head: Bytes::new(vec![0xff, 0xd8]),
    }
}

#[test]
fn a_map_a_struct_and_bytes_print_in_text_in_the_key_order_of_compact_json() {
    let text = finish_with(&[], COVERS, vec![cover(&[("ink", "red"), ("a", "b")])]);
    let json = finish_with(
        &["--json"],
        COVERS,
        vec![cover(&[("ink", "red"), ("a", "b")])],
    );

    assert_eq!(
        text.out,
        "LABELS        SIZE                   HEAD\n\
         a=b, ink=red  height=800, width=600  {\"base64\":\"/9g=\"}\n"
    );
    assert_eq!(
        json.out,
        "{\"schema\":\"tool/covers/v1\",\"data\":[{\"labels\":{\"a\":\"b\",\"ink\":\"red\"},\
         \"size\":{\"height\":800,\"width\":600},\"head\":{\"base64\":\"/9g=\"}}]}\n"
    );
}

#[test]
fn fields_prints_a_map_as_the_table_does_and_a_key_never_starts_a_line() {
    let flags = ["--fields", "labels"];
    let finished = finish_with(&flags, COVERS, vec![cover(&[("a\nb", "c\u{1b}[31m, d=e")])]);

    assert_eq!(finished.out, "LABELS\na\\nb=c\\u{1b}[31m, d=e\n");
}
