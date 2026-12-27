use std::ffi::OsString;

use super::{every_one, paged};

fn words(text: &[&str]) -> Vec<OsString> {
    text.iter().map(OsString::from).collect()
}

#[test]
fn a_command_line_without_limit_or_all_is_not_paged() {
    assert!(!paged(&words(&["books", "list", "--long"])));
}

#[test]
fn limit_all_and_limit_with_an_equals_sign_each_page_the_command_line() {
    assert!(paged(&words(&["books", "list", "--all"])));
    assert!(paged(&words(&["books", "list", "--limit", "5"])));
    assert!(paged(&words(&["books", "list", "--limit=5"])));
}

#[test]
fn a_limit_after_a_double_dash_does_not_page_the_command_line() {
    assert!(!paged(&words(&["run", "--", "--limit", "5"])));
}

#[test]
fn every_one_adds_all_at_the_end() {
    assert_eq!(
        every_one("shelf", &words(&["books", "list"])),
        "shelf books list --all"
    );
}

#[test]
fn every_one_puts_all_in_place_of_a_limit_and_its_value() {
    assert_eq!(
        every_one(
            "shelf",
            &words(&["books", "list", "--limit", "5", "--long"])
        ),
        "shelf books list --all --long"
    );
    assert_eq!(
        every_one("shelf", &words(&["books", "list", "--limit=5"])),
        "shelf books list --all"
    );
}

#[test]
fn every_one_adds_all_before_a_double_dash() {
    assert_eq!(
        every_one("shelf", &words(&["run", "--", "echo"])),
        "shelf run --all -- echo"
    );
}

#[test]
fn every_one_keeps_a_path_that_a_message_would_quote() {
    assert_eq!(
        every_one(
            "shelf",
            &words(&["books", "list", "--from", "lists/old.txt"])
        ),
        "shelf books list --from lists/old.txt --all"
    );
}

#[test]
fn every_one_withholds_a_value_that_a_message_would_not_quote() {
    assert_eq!(
        every_one(
            "shelf",
            &words(&["books", "list", "--owner", "op://vault/item"])
        ),
        "shelf books list --owner (not quoted) --all"
    );
    assert_eq!(
        every_one(
            "shelf",
            &words(&["books", "list", "--owner=doe@example.org"])
        ),
        "shelf books list (not quoted) --all"
    );
}
