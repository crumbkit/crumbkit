//! Tests for JSON in text output and for `Printable`.

use super::{Printable, escaped_json};
use crate::sink::role::Message;
use crate::{Lines, Sink, Style};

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

#[test]
fn a_styled_piece_carries_its_escape_codes_only_when_the_sink_wants_styles_for_the_message() {
    for (wants, expected) in [
        (true, "a \u{1b}[1mb\\u{1b}[2m\u{1b}[0m"),
        (false, "a b\\u{1b}[2m"),
    ] {
        let sink = Sink::new(Vec::new(), Vec::new()).styled_errors(wants);
        let mut message = Printable::for_message(&sink, Message::Note);

        message.text(format_args!("a "));
        message.styled(Style::Emphasis, format_args!("{}", "b\u{1b}[2m"));

        assert_eq!(message.as_str(), expected, "wants styles: {wants}");
    }
}
