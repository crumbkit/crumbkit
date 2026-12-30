//! Tests for the styles of a failure's text, which it carries only on a sink
//! whose error writer wants styles (ADR-0316).

use super::super::{Printing, print};
use super::{Missing, missing, run_list, two_causes};
use crate::{Recovery, Sink, Spelling};

/// Returns the text of `failure` on a sink whose error writer wants styles
/// when `styled` is set.
fn text(failure: &Missing, styled: bool) -> String {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let mut sink = Sink::new(&mut out, &mut err).styled_errors(styled);
    let command = &mut clap::Command::new("tool").subcommand(clap::Command::new("list"));
    print(
        &mut sink,
        false,
        Spelling::COLONS,
        Printing::default(),
        failure,
        command,
    );
    assert_eq!(out, Vec::<u8>::new());
    String::from_utf8(err).unwrap()
}

/// Returns the `help:` line of a styled failure whose hint is `hint`.
fn help(hint: &str) -> String {
    let text = text(&missing(Recovery::Hint(hint.to_owned())), true);
    let line = text.lines().find(|line| line.starts_with("  help:"));
    line.unwrap().to_owned()
}

#[test]
fn the_error_label_is_bold_red_a_command_is_bold_and_the_code_line_is_dim() {
    let failure = Missing {
        cause: Some(two_causes()),
        ..missing(run_list())
    };
    let plain = text(&failure, false);

    let styled = text(&failure, true);

    assert!(!plain.contains('\u{1b}'), "{plain:?}");
    let expected = plain
        .replace("error:", "\u{1b}[1m\u{1b}[31merror:\u{1b}[0m")
        .replace("`tool list`", "`\u{1b}[1mtool list\u{1b}[0m`")
        .replace(
            "code:  solar::planets::not_found",
            "\u{1b}[2mcode:  solar::planets::not_found\u{1b}[0m",
        );
    assert_eq!(styled, expected);
}

#[test]
fn each_command_between_backticks_of_a_hint_is_bold() {
    assert_eq!(
        help("run `a` or `b c`"),
        "  help:  run `\u{1b}[1ma\u{1b}[0m` or `\u{1b}[1mb c\u{1b}[0m`"
    );
}

#[test]
fn a_hint_whose_backticks_do_not_pair_stays_plain() {
    assert_eq!(
        help("remove the ` and run `a`"),
        "  help:  remove the ` and run `a`"
    );
}
