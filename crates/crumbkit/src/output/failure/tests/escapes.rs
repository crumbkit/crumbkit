//! Tests for how a failure's text prints a control character, a format
//! character and a line or paragraph separator.

use super::{Cause, Missing, fail_with, missing, run_list};
use crate::{Call, FieldValue, Recovery, Then};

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

/// Returns a call that shows the planet `name`.
fn show(name: &str) -> Call {
    Call::new(&["show"]).value("ids", name)
}

/// The `help:` line of a command that the text cannot show.
const UNAVAILABLE: &str = "\n  help:  no next step: the suggested command is not available\n";

#[test]
fn a_call_that_holds_an_escaped_character_prints_as_not_available_and_json_keeps_it() {
    let after = Recovery::After {
        repair: "start the telescope".to_owned(),
        then: Then::Run(show("Mars\u{2028}Venus")),
    };
    for recovery in [
        Recovery::Run(show("Mars\u{2028}Venus")),
        Recovery::Terminal(show("Mars\u{2028}Venus")),
        after,
    ] {
        let text = fail_with(&[], missing(recovery.clone()));
        let json = fail_with(&["--json"], missing(recovery));

        assert!(text.err.contains(UNAVAILABLE), "{}", text.err);
        assert!(
            json.out
                .contains("\"call\":\"tool show 'Mars\u{2028}Venus'\""),
            "{}",
            json.out
        );
    }
}

#[test]
fn a_call_with_every_value_of_a_field_prints_as_not_available_when_a_value_holds_an_escaped_character()
 {
    let failure = |names: &[&'static str]| Missing {
        fields: vec![(
            "left_out",
            FieldValue::List(names.iter().map(|&name| name.into()).collect()),
        )],
        ..missing(Recovery::Run(Call::new(&["show"]).all("ids", "left_out")))
    };

    let plain = fail_with(&[], failure(&["Mars", "Venus"]));
    let escaped = fail_with(&[], failure(&["Mars", "Ve\tnus"]));

    assert!(
        plain.err.contains("help:  run `tool show Mars Venus`\n"),
        "{}",
        plain.err
    );
    assert!(escaped.err.contains(UNAVAILABLE), "{}", escaped.err);
}

#[test]
fn an_alternative_takes_the_place_of_a_call_that_holds_an_escaped_character_in_text() {
    let failure = || Missing {
        alternatives: vec![Recovery::Run(show("a\tb")), run_list()],
        ..missing(Recovery::Run(show("Mars\nVenus")))
    };

    let text = fail_with(&[], failure());
    let json = fail_with(&["--json"], failure());

    assert_eq!(
        text.err,
        "error: the solar system has no planet Vulcan\n  help:  run `tool list`\n  code:  solar::planets::not_found\n"
    );
    assert!(
        json.out
            .contains(r#""recovery":{"kind":"run","call":"tool show 'Mars\nVenus'"}"#),
        "{}",
        json.out
    );
}
