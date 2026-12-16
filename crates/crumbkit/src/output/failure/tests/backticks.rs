//! Tests for how a failure's text prints a recovery whose command line holds
//! a backtick.

use super::{Missing, fail_with, missing, run_list};
use crate::{Call, FieldValue, Program, Recovery, Then};

/// The `help:` line of a command that the text cannot show.
const UNAVAILABLE: &str = "\n  help:  no next step: the suggested command is not available\n";

/// A word that holds a backtick.
const BACKTICK: &str = "a`b";

/// Returns a typed call of `show` with the word that holds a backtick.
fn typed_show() -> Call {
    Call::typed(vec!["show".to_owned(), BACKTICK.to_owned()])
}

#[test]
fn a_typed_call_whose_word_holds_a_backtick_prints_as_not_available_and_json_keeps_it() {
    let failure = || missing(Recovery::Run(typed_show()));

    let text = fail_with(&[], failure());
    let json = fail_with(&["--json"], failure());

    assert!(text.err.contains(UNAVAILABLE), "{}", text.err);
    assert!(!text.err.contains("run `"), "{}", text.err);
    assert!(
        json.out
            .contains(r#""recovery":{"kind":"run","call":"tool show 'a`b'"}"#),
        "{}",
        json.out
    );
}

#[test]
fn a_call_a_terminal_call_and_a_repair_whose_command_holds_a_backtick_print_as_not_available() {
    let show = || Call::new(&["show"]).value("ids", BACKTICK);
    for recovery in [
        Recovery::Run(show()),
        Recovery::Terminal(typed_show()),
        Recovery::After {
            repair: "start the telescope".to_owned(),
            then: Then::Run(show()),
        },
        Recovery::program(Program::new("git"), ["add", BACKTICK]),
    ] {
        let text = fail_with(&[], missing(recovery));

        assert!(text.err.contains(UNAVAILABLE), "{}", text.err);
        assert!(!text.err.contains("run `"), "{}", text.err);
    }
}

#[test]
fn a_call_with_every_value_of_a_field_prints_as_not_available_when_a_value_holds_a_backtick() {
    let typed = Call::typed_all(vec!["show".to_owned()], 1, "<ID>...".to_owned(), "left_out");
    let failure = Missing {
        fields: vec![(
            "left_out",
            FieldValue::List(vec!["Mars".into(), BACKTICK.into()]),
        )],
        ..missing(Recovery::Run(typed))
    };

    let text = fail_with(&[], failure);

    assert!(text.err.contains(UNAVAILABLE), "{}", text.err);
    assert!(!text.err.contains("run `"), "{}", text.err);
}

#[test]
fn a_call_with_every_value_of_an_absent_field_prints_as_not_available_when_it_holds_a_backtick() {
    let typed = Call::typed_all(
        vec!["show".to_owned(), BACKTICK.to_owned()],
        1,
        "<ID>...".to_owned(),
        "left_out",
    );

    let text = fail_with(&[], missing(Recovery::Run(typed)));

    assert!(text.err.contains(UNAVAILABLE), "{}", text.err);
    assert!(!text.err.contains("with every value of"), "{}", text.err);
}

#[test]
fn an_alternative_takes_the_place_of_a_typed_call_whose_word_holds_a_backtick() {
    let failure = Missing {
        alternatives: vec![run_list()],
        ..missing(Recovery::Run(typed_show()))
    };

    let text = fail_with(&[], failure);

    assert_eq!(
        text.err,
        "error: the solar system has no planet Vulcan\n  help:  run `tool list`\n  code:  solar::planets::not_found\n"
    );
}

#[test]
fn a_repair_sentence_that_holds_backticks_still_prints_before_its_command() {
    let failure = missing(Recovery::After {
        repair: "set `TELESCOPE`".to_owned(),
        then: Then::Run(Call::new(&["list"])),
    });

    let text = fail_with(&[], failure);

    assert!(
        text.err
            .contains("\n  help:  set `TELESCOPE`, then run `tool list`\n"),
        "{}",
        text.err
    );
}
