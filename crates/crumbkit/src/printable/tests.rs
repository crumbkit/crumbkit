//! Tests for JSON in text output and for `Printable`.

use super::{Printable, escaped_json};
use crate::Lines;

#[test]
fn json_holds_each_escaped_character_as_a_json_escape_that_reads_back() {
    let value = "a\u{7f}\u{202e}\u{e0001}";

    let json = escaped_json(serde_json::to_string(value).unwrap());

    assert_eq!(json, r#""a\u007f\u202e\udb40\udc01""#);
    assert_eq!(serde_json::from_str::<String>(&json).unwrap(), value);
}

#[test]
fn a_line_of_a_message_escapes_its_whole_text_and_keeps_the_lines_before_it() {
    let mut message = Printable::default();
    message.lines(&Lines::new(["one", "two"]));
    message.line(format_args!("{}: {}", "a\tb", "c\nd"));
    message.text(format_args!("e\u{2028}"));

    assert_eq!(message.as_str(), "one\ntwo\na\\tb: c\\nd\ne\\u{2028}");
}
