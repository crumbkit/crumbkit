//! Tests for `Lines`.

use std::borrow::Cow;

use super::{LABELS, Lines};

#[test]
fn a_string_is_one_line_and_its_line_feed_prints_as_its_escape() {
    assert_eq!(Lines::from("one\ntwo").printed(), Some(r"one\ntwo"));
}

#[test]
fn every_kind_of_string_gives_the_same_line() {
    let line = Lines::from("one");

    assert_eq!(Lines::from("one".to_owned()), line);
    assert_eq!(Lines::from(&"one".to_owned()), line);
    assert_eq!(Lines::from(Cow::Borrowed("one")), line);
    assert_eq!(Lines::from(Box::<str>::from("one")), line);
}

#[test]
fn a_list_prints_one_line_for_each_item_and_an_item_s_line_feed_prints_as_its_escape() {
    let lines = Lines::new(vec!["one", "two\nthree"]);

    assert_eq!(lines.printed(), Some("one\ntwo\\nthree"));
    assert_eq!(lines, Lines::new(["one", "two\nthree"]));
}

#[test]
fn an_empty_item_prints_a_blank_line_and_an_empty_list_prints_nothing() {
    assert_eq!(Lines::new(["one", "", "two"]).printed(), Some("one\n\ntwo"));
    assert_eq!(Lines::from("").printed(), Some(""));
    assert_eq!(Lines::new(Vec::<String>::new()).printed(), None);
}

#[test]
fn a_line_that_starts_with_a_label_prints_after_the_word_note_with_or_without_spaces_before_it() {
    for label in LABELS {
        assert_eq!(
            Lines::new(["one", &format!("  {label} two")]).printed(),
            Some(format!("one\nnote:   {label} two").as_str())
        );
    }
    assert_eq!(
        Lines::from("What to read Next: two").printed(),
        Some("What to read Next: two")
    );
    assert_eq!(Lines::from("note: two").printed(), Some("note: two"));
}
