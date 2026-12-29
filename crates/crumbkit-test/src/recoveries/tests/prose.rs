//! Tests for `recoveries/prose-command`, which finds a failure's advice
//! that writes one of the tool's own commands as text.

use clap::Command;
use crumbkit::Tool;
use crumbkit::help::Help;
use snapbox::Assert;
use snapbox::assert::Action;

use super::{CODES, OTHERS, SHOW_7, Setup, UNPROVOKED, failure, run};
use crate::allow::{Allow, Rule};
use crate::examples::Examples;
use crate::recoveries::{Failing, Recoveries, Unprovoked, check};
use crate::testing::panic_message;

/// The tool's command tree: `tool books show` and `tool books list`, with
/// the alias `b` for `books`, and the hidden command `tool debug`.
fn tree() -> Command {
    Command::new("tool")
        .subcommand(
            Command::new("books")
                .alias("b")
                .subcommand(Command::new("show"))
                .subcommand(Command::new("list")),
        )
        .subcommand(Command::new("debug").hide(true))
}

/// Returns the panic message of the check of `setup`'s tool on `command`
/// with `tool`, the starts `starts`, the opt-outs `allow` and the listed
/// codes `unprovoked`, or `None` when it passes.
fn checked_on(
    command: &Command,
    tool: &Tool,
    setup: &Setup,
    starts: &[Failing<'_>],
    allow: &[Allow],
    unprovoked: &[Unprovoked<'_>],
) -> Option<String> {
    let recoveries = Recoveries::new(Examples::new(&setup.script, "").allow(allow), CODES)
        .starts(starts)
        .unprovoked(unprovoked);
    panic_message(|| {
        check(
            command,
            tool,
            &recoveries,
            &setup.golden(),
            &Assert::new().action(Action::Overwrite),
        );
    })
}

/// Returns the panic message of the check of `setup`'s tool, which starts
/// with `SHOW_7`, with the opt-outs `allow`, or `None` when it passes.
fn checked(setup: &Setup, allow: &[Allow]) -> Option<String> {
    checked_on(&tree(), &Tool::new(), setup, SHOW_7, allow, OTHERS)
}

/// Returns the tool whose `books show 7` fails with
/// `tool::books::not_found` and offers `recovery`, a step in JSON.
fn tool(label: &str, recovery: &str) -> Setup {
    let show = failure("tool::books::not_found", recovery);
    Setup::new(label, &[("books show 7 --json", 1, show.as_str(), "")])
}

/// Returns a hint step with `text`, in JSON.
fn hint(text: &str) -> String {
    format!(r#"{{"kind":"hint","text":"{text}"}}"#)
}

/// The problem that the start `tool books show 7` reports for the advice
/// `text` of the kind `kind`, which names `tool books`.
fn finding(kind: &str, text: &str) -> String {
    format!(
        "the tool's recoveries break crumbkit's recovery rules:\n\
         tool books show 7: the start fails with tool::books::not_found, whose {kind} \"{text}\" \
         writes the tool's command `tool books` as text, which an agent cannot run. \
         Recovery::Run(Call) can run the command next, Recovery::after(repair, Then::Run(call)) \
         can run it after a repair, or an opt-out from `recoveries/prose-command` names \
         `tool books show` with a reason"
    )
}

#[test]
fn a_hint_that_writes_the_tools_command_in_backticks_fails_naming_the_code_and_the_text() {
    let text = "give an id that `tool books list` prints";
    let setup = tool("recoveries-prose-hint", &hint(text));

    assert_eq!(checked(&setup, &[]), Some(finding("hint", text)));
}

#[test]
fn a_hint_that_names_a_subcommand_by_its_alias_fails() {
    let text = "run tool b list, then pick an id";
    let setup = tool("recoveries-prose-alias", &hint(text));

    let message = checked(&setup, &[]).unwrap();

    assert!(
        message.contains("writes the tool's command `tool b` as text"),
        "{message}"
    );
}

#[test]
fn the_repair_of_an_after_step_that_writes_the_tools_command_fails() {
    let text = "run tool books list first";
    let recovery = format!(r#"{{"kind":"after","repair":"{text}","then":{{"kind":"retry"}}}}"#);
    let setup = tool("recoveries-prose-repair", &recovery);

    assert_eq!(checked(&setup, &[]), Some(finding("repair", text)));
}

#[test]
fn the_reason_of_a_none_step_in_an_alternative_that_writes_the_tools_command_fails() {
    let text = "the ids are those that tool books list prints.";
    let show = format!(
        r#"{{"schema":"tool/failure/v1","code":"tool::books::not_found","message":"m","recovery":{{"kind":"retry"}},"alternatives":[{{"kind":"none","reason":"{text}"}}]}}"#
    );
    let setup = Setup::new(
        "recoveries-prose-reason",
        &[("books show 7 --json", 1, show.as_str(), "")],
    );

    assert_eq!(checked(&setup, &[]), Some(finding("reason", text)));
}

#[test]
fn a_hint_that_names_the_tool_before_a_word_that_is_no_visible_subcommand_passes() {
    let again = tool(
        "recoveries-prose-again",
        &hint("free some space and run tool again"),
    );
    let hidden = tool(
        "recoveries-prose-hidden",
        &hint("run `tool debug` to see more"),
    );
    let flag = tool(
        "recoveries-prose-flag",
        &hint("run tool --books to see more"),
    );
    let word = tool(
        "recoveries-prose-word",
        &hint("open the books list in an editor"),
    );

    assert_eq!(checked(&again, &[]), None);
    assert_eq!(checked(&hidden, &[]), None);
    assert_eq!(checked(&flag, &[]), None);
    assert_eq!(checked(&word, &[]), None);
}

#[test]
fn a_tool_with_a_name_of_two_words_matches_both_words() {
    let command = Command::new("cargo").subcommand(
        Command::new("crumbkit").subcommand(
            Command::new("books")
                .subcommand(Command::new("show"))
                .subcommand(Command::new("list")),
        ),
    );
    let tool = Tool::new().help(Help::new().root(&["crumbkit"]));
    let starts = [Failing::new(
        super::NOT_FOUND,
        &["crumbkit", "books", "show", "7"],
    )];
    // The tool's name is the last word of its help root, so its failure
    // documents are `crumbkit/failure/v1`.
    let answer = |label, text| {
        let show = failure("tool::books::not_found", &hint(text))
            .replace("tool/failure/v1", "crumbkit/failure/v1");
        Setup::new(
            label,
            &[("crumbkit books show 7 --json", 1, show.as_str(), "")],
        )
    };
    let named = answer("recoveries-prose-two", "run `cargo crumbkit books list`");
    let other = answer(
        "recoveries-prose-cargo",
        "run `cargo build` to see the errors",
    );

    let message = checked_on(&command, &tool, &named, &starts, &[], OTHERS).unwrap();

    assert!(
        message.contains("writes the tool's command `cargo crumbkit books` as text"),
        "{message}"
    );
    assert_eq!(
        checked_on(&command, &tool, &other, &starts, &[], OTHERS),
        None
    );
}

#[test]
fn the_advice_of_a_failure_with_a_crumbkit_code_is_not_read() {
    let show = failure("tool::books::not_found", &run("tool books list"));
    let declined = failure(
        "tool::confirmation::declined",
        &hint("run tool books list to see the ids"),
    );
    let setup = Setup::new(
        "recoveries-prose-crumbkit",
        &[
            ("books show 7 --json", 1, show.as_str(), ""),
            ("books list --json", 1, declined.as_str(), ""),
        ],
    );

    assert_eq!(checked(&setup, &[]), None);
}

#[test]
fn an_opt_out_that_names_the_failing_command_excuses_the_text_and_a_stale_one_fails() {
    let setup = tool(
        "recoveries-prose-opt-out",
        &hint("run tool books list to see the ids"),
    );
    let clean = tool("recoveries-prose-clean", r#"{"kind":"retry"}"#);
    let allow = [Allow::new(
        Rule::ProseCommand,
        "books show",
        "The hint moves to a typed step in the next release.",
    )];

    assert_eq!(checked(&setup, &allow), None);
    assert_eq!(
        checked(&clean, &allow).as_deref(),
        Some(
            "the tool's recoveries break crumbkit's recovery rules:\n\
             the opt-out from `recoveries/prose-command` for `tool books show` excuses no problem, so it is stale"
        )
    );
}

#[test]
fn a_step_that_fails_with_advice_that_writes_the_tools_command_is_named_in_the_problem() {
    let show = failure("tool::books::not_found", &run("tool books list"));
    let list = failure(
        "tool::books::unreadable",
        &hint("run `tool books show 1` to read one"),
    );
    let setup = Setup::new(
        "recoveries-prose-step",
        &[
            ("books show 7 --json", 1, show.as_str(), ""),
            ("books list --json", 1, list.as_str(), ""),
        ],
    );

    let message = checked_on(&tree(), &Tool::new(), &setup, SHOW_7, &[], UNPROVOKED).unwrap();

    assert!(
        message.contains(
            "tool books show 7: the step `tool books list` fails with tool::books::unreadable, whose hint"
        ),
        "{message}"
    );
    assert!(
        message.contains("names `tool books list` with a reason"),
        "{message}"
    );
}

/// The command tree of `tree`, whose root also declares the option
/// `-C <dir>` (long form `--dir`), which takes a value, and the flag
/// `--quiet`.
fn optioned() -> Command {
    tree()
        .arg(
            clap::Arg::new("dir")
                .short('C')
                .long("dir")
                .value_name("DIR")
                .action(clap::ArgAction::Set),
        )
        .arg(
            clap::Arg::new("quiet")
                .long("quiet")
                .action(clap::ArgAction::SetTrue),
        )
}

/// Returns the panic message of the check of the tool of `optioned`, whose
/// `books show 7` offers a hint with `text`, or `None` when it passes.
fn checked_hint(label: &str, text: &str) -> Option<String> {
    let setup = tool(label, &hint(text));
    checked_on(&optioned(), &Tool::new(), &setup, SHOW_7, &[], OTHERS)
}

/// Asserts that the hint `text` fails the check, naming `named` as the
/// tool's command that it writes.
fn assert_names(label: &str, text: &str, named: &str) {
    let message = checked_hint(label, text).unwrap_or_else(|| panic!("\"{text}\" passed"));
    let expected = format!("writes the tool's command `{named}` as text");
    assert!(message.contains(&expected), "{message}");
}

#[test]
fn a_hint_with_a_value_option_before_the_subcommand_fails() {
    assert_names(
        "recoveries-prose-value",
        "run tool -C dir books list",
        "tool -C dir books",
    );
    assert_names(
        "recoveries-prose-long-value",
        "run tool --dir dir books list",
        "tool --dir dir books",
    );
}

#[test]
fn a_hint_with_an_option_joined_to_its_value_fails() {
    assert_names(
        "recoveries-prose-equals",
        "run tool --dir=x books",
        "tool --dir=x books",
    );
    assert_names(
        "recoveries-prose-joined",
        "tool -Cdir books",
        "tool -Cdir books",
    );
}

#[test]
fn a_hint_with_a_flag_before_the_subcommand_fails() {
    assert_names(
        "recoveries-prose-quiet",
        "run tool --quiet books list",
        "tool --quiet books",
    );
    // A flag that the root does not declare takes no value either.
    assert_names(
        "recoveries-prose-verbose",
        "run tool --verbose books list",
        "tool --verbose books",
    );
}

#[test]
fn a_hint_that_writes_the_tool_name_with_a_capital_fails() {
    assert_names(
        "recoveries-prose-capital",
        "Tool books list prints the ids",
        "Tool books",
    );
}

#[test]
fn a_hint_with_an_undeclared_option_before_a_word_that_is_no_subcommand_passes() {
    assert_eq!(
        checked_hint(
            "recoveries-prose-undeclared",
            "run tool --books to see more"
        ),
        None
    );
    assert_eq!(
        checked_hint("recoveries-prose-short", "tool -x again"),
        None
    );
}
