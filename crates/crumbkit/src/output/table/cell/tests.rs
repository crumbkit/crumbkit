//! Tests for the text of one table cell.

use proptest::prelude::*;
use serde_json::{Value, json};

use super::cell;
use crate::Bytes;
use crate::printable::is_escaped;

/// Returns the text of the cell of `value` in a column without a word for
/// its empty cells.
fn text(value: &Value) -> String {
    cell(Some(value), None).into_owned()
}

#[test]
fn a_list_of_text_numbers_and_booleans_prints_with_commas_between_its_items() {
    for (value, expected) in [
        (
            json!(["PORT=22158", "port.http=22157"]),
            "PORT=22158, port.http=22157",
        ),
        (json!(["gothic"]), "gothic"),
        (json!([22157, -3, 0.5, true]), "22157, -3, 0.5, true"),
        (
            json!(["Austen, Jane", "say \"hi\""]),
            "Austen, Jane, say \"hi\"",
        ),
    ] {
        assert_eq!(text(&value), expected);
    }
}

#[test]
fn a_list_that_holds_null_an_empty_text_or_a_nested_value_prints_as_json() {
    for value in [
        json!(["a", null]),
        json!([""]),
        json!(["a", ""]),
        json!([["a"], ["b"]]),
        json!([{"name": "db"}]),
        json!(["a", []]),
    ] {
        assert_eq!(text(&value), value.to_string());
    }
}

#[test]
fn a_map_of_text_numbers_and_booleans_prints_each_key_with_its_value() {
    for (value, expected) in [
        (
            json!({"PORT": 22157, "port.http": 22158}),
            "PORT=22157, port.http=22158",
        ),
        (
            json!({"level": "debug", "on": true}),
            "level=debug, on=true",
        ),
        // The text shows where a key, a value or an item ends only when none
        // of them holds a separator, and `--json` has the exact values.
        (json!({"a=b": "c, d=e"}), "a=b=c, d=e"),
    ] {
        assert_eq!(text(&value), expected);
    }
}

#[test]
fn a_map_that_holds_null_an_empty_text_or_a_nested_value_prints_as_json() {
    for value in [
        json!({"a": null}),
        json!({"a": "", "b": 1}),
        json!({"": 1}),
        json!({"a": {"b": 1}}),
        json!({"a": ["b"]}),
        json!({"a": []}),
    ] {
        assert_eq!(text(&value), value.to_string());
    }
}

#[test]
fn bytes_that_are_not_utf_8_print_as_json_and_a_map_with_other_keys_or_values_does_not() {
    let bytes = serde_json::to_value(Bytes::new(vec![0xff])).unwrap();
    assert_eq!(text(&bytes), r#"{"base64":"/w=="}"#);

    for (value, expected) in [
        (json!({"base64": 22157}), "base64=22157"),
        (json!({"base64": "off"}), "base64=off"),
        (json!({"Base64": "/w=="}), "Base64=/w=="),
        (
            json!({"base64": "/w==", "hex": "ff"}),
            "base64=/w==, hex=ff",
        ),
    ] {
        assert_eq!(text(&value), expected);
    }
}

#[test]
fn an_empty_list_and_an_empty_object_print_as_a_missing_value_does() {
    for value in [json!([]), json!({}), Value::Null] {
        assert_eq!(text(&value), "-", "{value}");
    }
    assert_eq!(cell(None, None), "-");
    assert_eq!(text(&json!("")), "");
}

#[test]
fn a_columns_word_shows_in_its_empty_cells_and_never_for_null_or_a_missing_field() {
    for value in [json!([]), json!({}), json!("")] {
        assert_eq!(cell(Some(&value), Some("none")), "none", "{value}");
    }
    assert_eq!(cell(Some(&Value::Null), Some("none")), "-");
    assert_eq!(cell(None, Some("none")), "-");
    for (value, expected) in [
        (json!(["ana@example.com"]), "ana@example.com"),
        (json!(0), "0"),
        (json!(false), "false"),
    ] {
        assert_eq!(cell(Some(&value), Some("none")), expected);
    }
}

#[test]
fn an_item_and_a_word_print_their_control_characters_as_escapes() {
    let value = json!(["a\nb", "c\u{202e}d"]);

    assert_eq!(text(&value), r"a\nb, c\u{202e}d");
    assert_eq!(cell(Some(&json!([])), Some("no\tone")), r"no\tone");
    assert_eq!(text(&json!({"a\nb": "c\u{202e}d"})), r"a\nb=c\u{202e}d");
    // A list or a map that prints as JSON keeps JSON's own escapes.
    assert_eq!(text(&json!(["a\u{202e}", null])), r#"["a\u202e",null]"#);
    assert_eq!(text(&json!({"a\u{202e}": null})), r#"{"a\u202e":null}"#);
}

proptest! {
    #[test]
    fn a_list_never_prints_a_character_that_leaves_its_line(items in prop::collection::vec(any::<String>(), 0..5)) {
        prop_assert!(!text(&json!(items)).chars().any(is_escaped));
    }

    #[test]
    fn a_map_never_prints_a_character_that_leaves_its_line(fields in prop::collection::btree_map(any::<String>(), any::<String>(), 0..5)) {
        prop_assert!(!text(&json!(fields)).chars().any(is_escaped));
    }
}
