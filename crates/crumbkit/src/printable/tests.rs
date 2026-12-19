//! Tests for `escaped`, for JSON in text output, and for `Printable`.

use std::borrow::Cow;

use super::{FORMAT, Printable, escaped, escaped_json, is_format};
use crate::Lines;

#[test]
fn a_soft_hyphen_prints_as_its_unicode_escape() {
    assert_eq!(escaped("co\u{ad}operate"), "co\\u{ad}operate");
}

#[test]
fn ordinary_text_with_letters_outside_ascii_is_borrowed_unchanged() {
    let text = "Brontë é 日本 \u{301}";

    let printed = escaped(text);

    assert!(
        matches!(printed, Cow::Borrowed(borrowed) if borrowed == text),
        "{printed:?}"
    );
}

#[test]
fn the_format_character_table_is_sorted_and_its_ranges_do_not_overlap() {
    for (&(first, last), &(next, _)) in FORMAT.iter().zip(FORMAT.iter().skip(1)) {
        assert!(first <= last && last < next, "{first:x} {last:x} {next:x}");
    }
}

#[test]
fn the_first_and_last_code_point_of_each_format_range_is_a_format_character() {
    for &(first, last) in FORMAT {
        for point in [first, last] {
            let character = char::from_u32(point).unwrap();
            assert!(is_format(character), "{point:x}");
        }
    }
}

#[test]
fn a_code_point_next_to_a_format_range_is_not_a_format_character() {
    for &(first, last) in FORMAT {
        for point in [first - 1, last + 1] {
            let character = char::from_u32(point).unwrap();
            assert!(!is_format(character), "{point:x}");
        }
    }
}

#[test]
fn a_control_a_format_and_a_separator_character_each_print_as_their_escape() {
    assert_eq!(
        escaped("a\nb\u{1b}c\u{200b}d\u{2028}e\u{2029}"),
        r"a\nb\u{1b}c\u{200b}d\u{2028}e\u{2029}"
    );
}

#[test]
fn text_that_was_escaped_before_is_borrowed_unchanged() {
    let once = escaped("a\nb");

    assert!(matches!(escaped(&once), Cow::Borrowed(_)));
}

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
