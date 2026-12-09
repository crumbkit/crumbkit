use super::{Program, RULE, is_program, parse};
use crate::testing::named_tool;

#[test]
fn a_name_of_lowercase_letters_digits_dashes_and_underscores_that_starts_with_a_letter_is_a_program()
 {
    for name in [
        "flightdeck",
        "f",
        "cargo-crumbkit",
        "my_tool2",
        &"a".repeat(32),
    ] {
        assert!(is_program(name), "{name}");
        assert_eq!(Program::new(name).unwrap().as_str(), name);
    }
}

#[test]
fn an_empty_long_upper_case_or_punctuated_name_or_one_that_starts_with_a_digit_is_not_a_program() {
    for name in [
        "",
        &"a".repeat(33),
        "Flightdeck",
        "2fa",
        "-flightdeck",
        "_flightdeck",
        "flight deck",
        "flight.deck",
        "flightdéck",
        "--password=hunter2",
    ] {
        assert!(!is_program(name), "{name}");
        assert_eq!(Program::new(name), None, "{name}");
    }
}

#[test]
fn the_parser_names_the_pattern_when_it_refuses_a_name() {
    assert_eq!(parse("flightdeck"), Ok(Program::new("flightdeck").unwrap()));
    assert!(
        parse("Flight Deck")
            .unwrap_err()
            .contains("1 to 32 lowercase letters")
    );
}

#[test]
fn the_rule_that_every_adopting_tool_prints_gives_an_example_that_names_no_tool() {
    let example = RULE.rsplit_once("such as ").map(|(_, example)| example);

    assert_eq!(named_tool(RULE), None, "{RULE}");
    assert!(example.is_some_and(is_program), "{RULE}");
}

#[test]
fn the_tool_check_finds_a_tool_that_a_text_names_and_passes_a_neutral_example() {
    assert_eq!(named_tool("such as Flightdeck."), Some("flightdeck"));
    assert_eq!(named_tool("such as test-runner"), None);
}
