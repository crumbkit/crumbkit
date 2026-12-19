//! Tests for `--yes` and `Run::confirm_to`.

use clap::{Args as _, Command, CommandFactory as _, Parser, Subcommand};

use super::Yes;
use crate::twins::assert_one_word_apart;
use crate::{Call, DryRun, Error, NoInput, Recovery, Run, Sink, Spelling, Tool, ViewFlags};

/// A tool whose `remove` command takes `--dry-run` and `--yes`.
#[derive(Parser)]
#[command(name = "tool")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
    #[command(flatten)]
    view: ViewFlags,
    #[command(flatten)]
    no_input: NoInput,
}

#[derive(Subcommand)]
enum Commands {
    Remove {
        names: Vec<String>,
        #[command(flatten)]
        dry_run: DryRun,
        #[command(flatten)]
        yes: Yes,
    },
}

/// What `confirm_to` returned and wrote.
struct Confirmed {
    result: Result<(), Error>,
    err: String,
}

/// Parses `tool` followed by `words` with crumbkit's `parse_to`, which
/// records a `--dry-run` among them, and asks "Remove Pluto?" with `input` as the caller's
/// answer, through a sink that is `interactive` or not.
fn confirm(words: &[&str], input: &str, interactive: bool) -> Confirmed {
    confirm_with(&Tool::new(), words, input, interactive)
}

/// Asks as [`confirm`] does, with the tool parsed against `tool`.
fn confirm_with(tool: &Tool, words: &[&str], input: &str, interactive: bool) -> Confirmed {
    let args = std::iter::once("tool").chain(words.iter().copied());
    let mut sink = Sink::new(Vec::new(), Vec::new());
    let (tool_name, mut output) = crate::parse_to::<Cli>(&mut sink, tool, args).unwrap();
    let Commands::Remove { yes, .. } = tool_name.command;
    let mut err = Vec::new();
    let mut sink = Sink::with_input(Vec::new(), &mut err, input.as_bytes(), interactive);
    let result = output.confirm_to(&mut sink, yes, "Remove Pluto?");
    Confirmed {
        result,
        err: String::from_utf8(err).unwrap(),
    }
}

/// Returns what `confirm_to` writes for `question` at a terminal.
fn asked(question: impl Into<crate::Lines>) -> String {
    let words = ["tool", "remove", "pluto"];
    let mut sink = Sink::new(Vec::new(), Vec::new());
    let (cli, mut output) = crate::parse_to::<Cli>(&mut sink, &Tool::new(), words).unwrap();
    let Commands::Remove { yes, .. } = cli.command;
    let mut err = Vec::new();
    let mut sink = Sink::with_input(Vec::new(), &mut err, &b"y\n"[..], true);
    output.confirm_lines_to(&mut sink, yes, question).unwrap();
    String::from_utf8(err).unwrap()
}

/// Returns the code of `result`'s failure in the colon spelling.
fn code(result: &Result<(), Error>) -> String {
    let failure = result.as_ref().unwrap_err().failure();
    Spelling::COLONS.spell(failure.code())
}

#[test]
fn yes_proceeds_without_asking() {
    let confirmed = confirm(&["remove", "pluto", "--yes"], "", true);

    assert!(confirmed.result.is_ok());
    assert_eq!(confirmed.err, "");
}

#[test]
fn a_dry_run_proceeds_without_asking() {
    let confirmed = confirm(&["remove", "pluto", "--dry-run"], "", false);

    assert!(confirmed.result.is_ok());
    assert_eq!(confirmed.err, "");
}

#[test]
fn at_a_terminal_y_or_yes_in_any_case_proceeds() {
    for answer in ["y\n", "Y\n", "yes\n", " YES \r\n"] {
        let confirmed = confirm(&["remove", "pluto"], answer, true);

        assert!(confirmed.result.is_ok(), "{answer:?}");
        assert_eq!(confirmed.err, "Remove Pluto? [y/N] ");
    }
}

#[test]
fn at_a_terminal_any_other_answer_or_no_answer_declines_with_exit_code_1() {
    for answer in ["n\n", "\n", "yep\n", ""] {
        let confirmed = confirm(&["remove", "pluto"], answer, true);

        assert_eq!(
            code(&confirmed.result),
            "crumbkit::confirmation::declined",
            "{answer:?}"
        );
        let failure = confirmed.result.as_ref().unwrap_err().failure();
        assert!(matches!(failure.recovery(), Recovery::None { .. }));
    }
}

#[test]
fn without_a_terminal_the_run_fails_with_the_same_command_and_yes_as_its_recovery() {
    let refused = ["remove", "Le Guin", "--", "-7"];
    let admitted = ["remove", "Le Guin", "--yes", "--", "-7"];
    assert_one_word_apart(&refused, &admitted);
    assert!(confirm(&admitted, "", false).result.is_ok());
    let confirmed = confirm(&refused, "y\n", false);

    assert_eq!(confirmed.err, "");
    assert_eq!(code(&confirmed.result), "crumbkit::confirmation::needs_yes");
    let failure = confirmed.result.as_ref().unwrap_err().failure();
    let words = ["remove", "Le Guin", "--yes", "--", "-7"].map(str::to_owned);
    assert_eq!(
        failure.recovery(),
        Recovery::Run(Call::typed(words.to_vec()))
    );
}

#[test]
fn a_tool_that_parses_with_clap_alone_gets_the_same_command_and_yes_as_its_recovery() {
    let words = ["tool", "remove", "pluto"];
    let tool = Cli::try_parse_from(words).unwrap();
    let mut output = Run::new(
        tool.view,
        DryRun::default(),
        Cli::command(),
        &Tool::new(),
        words,
    )
    .unwrap();
    let mut sink = Sink::new(Vec::new(), Vec::new());

    let result = output.confirm_to(&mut sink, Yes::default(), "Remove Pluto?");

    assert_eq!(code(&result), "crumbkit::confirmation::needs_yes");
    let words = ["remove", "pluto", "--yes"].map(str::to_owned);
    assert_eq!(
        result.unwrap_err().failure().recovery(),
        Recovery::Run(Call::typed(words.to_vec()))
    );
}

#[test]
fn yes_is_the_flag_yes_and_serializes_as_one_field() {
    let command = Yes::augment_args(Command::new("remove"));
    let arg = command.get_arguments().next().unwrap();
    assert_eq!(arg.get_long(), Some("yes"));

    let tool = Cli::try_parse_from(["tool", "remove", "--yes"]).unwrap();
    let Commands::Remove { yes, .. } = tool.command;
    assert_eq!(serde_json::to_string(&yes).unwrap(), "{\"yes\":true}");
}

#[test]
fn dry_run_and_yes_add_their_flags_and_no_argument_group() {
    let command = Cli::command();
    let remove = command.find_subcommand("remove").unwrap();

    let groups: Vec<&str> = remove
        .get_groups()
        .map(|group| group.get_id().as_str())
        .collect();

    assert!(!groups.contains(&"DryRun"), "{groups:?}");
    assert!(!groups.contains(&"Yes"), "{groups:?}");
    assert!(
        remove
            .get_arguments()
            .any(|arg| arg.get_long() == Some("dry-run"))
    );
    assert!(
        remove
            .get_arguments()
            .any(|arg| arg.get_long() == Some("yes"))
    );
}

#[test]
fn no_input_fails_with_needs_yes_without_asking_at_a_terminal() {
    assert_one_word_apart(&["remove", "pluto", "--no-input"], &["remove", "pluto"]);
    assert!(confirm(&["remove", "pluto"], "y\n", true).result.is_ok());
    let confirmed = confirm(&["remove", "pluto", "--no-input"], "y\n", true);

    assert_eq!(code(&confirmed.result), "crumbkit::confirmation::needs_yes");
    assert_eq!(confirmed.err, "");
}

#[test]
fn with_terminal_detection_off_confirm_fails_with_needs_yes_without_asking_at_a_terminal() {
    const QUIET: Tool = Tool::new().output(
        crate::tool::Output::new().without_terminal_detection("Our CI runs in a pseudo-terminal."),
    );
    let refused = ["remove", "pluto"];
    let admitted = ["remove", "pluto", "--yes"];
    assert_one_word_apart(&refused, &admitted);
    assert!(confirm_with(&QUIET, &admitted, "", true).result.is_ok());

    let confirmed = confirm_with(&QUIET, &refused, "y\n", true);

    assert_eq!(confirmed.err, "");
    assert_eq!(code(&confirmed.result), "crumbkit::confirmation::needs_yes");
}

#[test]
fn a_tool_that_parses_with_clap_alone_keeps_the_tools_terminal_detection() {
    const QUIET: Tool = Tool::new().output(
        crate::tool::Output::new().without_terminal_detection("Our CI runs in a pseudo-terminal."),
    );
    let mut output = Run::new(
        ViewFlags::new(),
        DryRun::default(),
        Cli::command(),
        &QUIET,
        ["tool", "remove"],
    )
    .unwrap();
    let mut err = Vec::new();
    let mut sink = Sink::with_input(Vec::new(), &mut err, &b"y\n"[..], true);

    let result = output.confirm_to(&mut sink, Yes::default(), "Remove Pluto?");

    assert_eq!(String::from_utf8(err).unwrap(), "");
    assert_eq!(code(&result), "crumbkit::confirmation::needs_yes");
}

#[test]
fn a_question_prints_its_characters_as_a_table_cell_does() {
    assert_eq!(
        asked("Remove \u{201c}Emma\nand others\u{201d}?"),
        "Remove \u{201c}Emma\\nand others\u{201d}? [y/N] "
    );
}

#[test]
fn a_question_that_starts_with_a_label_prints_after_the_word_note() {
    assert_eq!(asked("help: remove it?"), "note: help: remove it? [y/N] ");
}

#[test]
fn a_question_that_is_a_list_prints_one_line_for_each_item_and_asks_on_the_last() {
    assert_eq!(
        asked(crate::Lines::new([
            "The shelf holds:",
            "",
            "  Emma\nby Austen",
            "Remove it?"
        ])),
        "The shelf holds:\n\n  Emma\\nby Austen\nRemove it? [y/N] "
    );
}
