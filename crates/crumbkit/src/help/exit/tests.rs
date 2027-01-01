//! Tests for declared exit codes: which commands a code covers, which
//! codes a range holds and the note of `commands list`.

use super::{Exit, note};
use crate::codes::{CLI_USAGE, VERSION_CONFLICT};
use crate::tool::Failures;
use crate::{Code, Tool};

const LOCKED: Code<'static> = Code::from_spelling("ledger::rows::locked");

/// A code that every command returns.
const BUSY: Exit = Exit::new(3, "The catalogue was locked by another run.");

/// A code that two branches return.
const TIMED_OUT: Exit =
    Exit::new(124, "The download ran out of time.").commands(&[&["books", "import"], &["sync"]]);

/// A range of codes that the downloader passes on.
const PASSED_ON: Exit = Exit::range(124, 125, "The downloader ended with its own code.");

#[test]
fn a_range_holds_each_code_from_its_first_to_its_last_and_nothing_outside() {
    assert_eq!(PASSED_ON.codes(), 124..=125);
    assert!(PASSED_ON.codes().contains(&124));
    assert!(PASSED_ON.codes().contains(&125));
    assert!(!PASSED_ON.codes().contains(&123));
    assert!(!PASSED_ON.codes().contains(&126));
    assert_eq!(PASSED_ON.code(), 124);
}

#[test]
fn a_single_code_holds_only_itself() {
    assert_eq!(BUSY.codes(), 3..=3);
    assert_eq!(BUSY.code(), 3);
}

#[test]
fn the_note_names_a_range_by_its_first_and_last_code() {
    const TOOL: Tool = Tool::new().failures(Failures::new().exits(&[BUSY, PASSED_ON]));

    assert_eq!(
        note("shelf", &TOOL),
        "Exit codes: 0, 1 and 2 apply to every command, and shelf adds 3 and 124-125. `shelf help exit-codes` describes them."
    );
}

#[test]
fn a_code_without_commands_covers_every_command_and_the_root() {
    assert!(BUSY.covers(&[]));
    assert!(BUSY.covers(&["books", "list"]));
}

#[test]
fn a_code_with_commands_covers_each_named_command_and_the_commands_below_it() {
    assert!(TIMED_OUT.covers(&["books", "import"]));
    assert!(TIMED_OUT.covers(&["sync", "now"]));
    assert!(!TIMED_OUT.covers(&["books"]));
    assert!(!TIMED_OUT.covers(&["books", "list"]));
    assert!(!TIMED_OUT.covers(&[]));
}

#[test]
fn the_note_names_the_codes_of_every_command_and_the_topic_when_the_tool_declares_none() {
    assert_eq!(
        note("shelf", &Tool::new()),
        "Exit codes: 0, 1 and 2 apply to every command. `shelf help exit-codes` describes them."
    );
}

#[test]
fn the_note_names_each_of_the_tool_s_codes() {
    const ONE: Tool = Tool::new().failures(Failures::new().exits(&[TIMED_OUT]));
    const THREE: Tool =
        Tool::new().failures(Failures::new().exits(&[BUSY, Exit::new(4, "Four."), TIMED_OUT]));

    assert_eq!(
        note("shelf", &ONE),
        "Exit codes: 0, 1 and 2 apply to every command, and shelf adds 124. `shelf help exit-codes` describes them."
    );
    assert_eq!(
        note("shelf", &THREE),
        "Exit codes: 0, 1 and 2 apply to every command, and shelf adds 3, 4 and 124. `shelf help exit-codes` describes them."
    );
}

/// A tool record that gives a refused command line 64 in place of 2.
const USAGE_64: Tool = Tool::new().failures(
    Failures::new().exits(&[Exit::new(
        64,
        "The command line was refused. The refusal names the help to read.",
    )
    .failures(&[CLI_USAGE])]),
);

#[test]
fn the_note_names_0_and_1_as_applying_to_every_command_when_the_tool_gives_a_refusal_another_code()
{
    assert_eq!(
        note("shelf", &USAGE_64),
        "Exit codes: 0 and 1 apply to every command, and shelf adds 64. `shelf help exit-codes` describes them."
    );
}

const USAGE_EXIT: Tool = Tool::new().failures(Failures::new().exits(&[
    Exit::new(64, "The command line was refused.").failures(&[CLI_USAGE]),
    Exit::new(3, "The ledger was locked.").failures(&[LOCKED]),
]));

#[test]
fn a_failure_exits_with_the_number_that_the_tool_lists_for_its_code() {
    assert_eq!(USAGE_EXIT.failure_exit(CLI_USAGE), 64);
    assert_eq!(USAGE_EXIT.failure_exit(LOCKED), 3);
}

#[test]
fn a_runtime_code_with_the_segments_of_a_listed_code_exits_with_that_code_s_number() {
    let reason = String::from("locked");
    let text = format!("ledger::rows::{reason}");
    let code = Code::runtime(&text).unwrap();

    assert_eq!(USAGE_EXIT.failure_exit(code), 3);
}

#[test]
fn a_range_that_lists_a_failure_code_does_not_decide_the_exit_of_that_failure() {
    const RANGE: Tool = Tool::new().failures(Failures::new().exits(&[
        Exit::range(64, 78, "The importer ended with its own code.").failures(&[LOCKED]),
    ]));

    assert_eq!(RANGE.failure_exit(LOCKED), 1);
}

#[test]
fn a_failure_that_no_exit_lists_exits_with_1_and_a_refusal_with_2() {
    assert_eq!(USAGE_EXIT.failure_exit(VERSION_CONFLICT), 1);
    assert_eq!(Tool::new().failure_exit(LOCKED), 1);
    assert_eq!(Tool::new().failure_exit(CLI_USAGE), 2);
}

#[test]
fn a_refused_command_line_prints_the_tool_s_usage_code_and_exits_with_the_code_its_tool_lists() {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let command = clap::Command::new("ledger").arg(clap::Arg::new("id"));

    let stop = crate::parse::tests::parse_tree_to::<()>(
        &mut crate::Sink::new(&mut out, &mut err),
        command,
        &USAGE_EXIT,
        ["ledger", "--srot"],
    )
    .err()
    .unwrap();

    assert_eq!(stop.exit_code(), std::process::ExitCode::from(64));
    let err = String::from_utf8(err).unwrap();
    assert!(err.ends_with("  code:  ledger::cli::usage\n"), "{err}");
}
