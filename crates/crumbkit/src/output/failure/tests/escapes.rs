//! Tests for how a failure's text prints a control character, a format
//! character and a line or paragraph separator.

use super::{Cause, Missing, fail_with, missing};
use crate::Recovery;

#[test]
fn a_control_character_in_a_value_prints_as_its_escape() {
    let failure = Missing {
        message: "no planet\nVulcan",
        cause: Some(Cause {
            message: "tab\there",
            source: None,
        }),
        ..missing(Recovery::Hint("\u{1b}[1mlook\u{1b}[0m".to_owned()))
    };

    let finished = fail_with(&[], failure);

    let expected = "\
error: no planet\\nVulcan
  cause: tab\\there
  help:  \\u{1b}[1mlook\\u{1b}[0m
  code:  solar::planets::not_found
";
    assert_eq!(finished.err, expected);
}

#[test]
fn a_format_character_in_a_failure_message_prints_as_its_escape() {
    let failure = Missing {
        message: "no planet \u{202e}nacluV",
        ..missing(Recovery::Retry)
    };

    let finished = fail_with(&[], failure);

    assert!(
        finished
            .err
            .starts_with("error: no planet \\u{202e}nacluV\n"),
        "{}",
        finished.err
    );
}

#[test]
fn a_line_or_paragraph_separator_in_a_message_a_cause_and_a_help_line_prints_as_its_escape() {
    let failure = Missing {
        message: "no planet\u{2028}Vulcan",
        cause: Some(Cause {
            message: "lost\u{2029}here",
            source: None,
        }),
        ..missing(Recovery::Hint("look\u{2028}up".to_owned()))
    };

    let finished = fail_with(&[], failure);

    let expected = "\
error: no planet\\u{2028}Vulcan
  cause: lost\\u{2029}here
  help:  look\\u{2028}up
  code:  solar::planets::not_found
";
    assert_eq!(finished.err, expected);
}
