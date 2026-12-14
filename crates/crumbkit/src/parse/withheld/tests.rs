//! Tests for `Refused::withhold_typed`: a refusal fixed this way prints none
//! of the words that the caller typed, in its text, its JSON message, its
//! fields or its recovery, and still names what the tool declares.

use clap::{Arg, ArgAction, Args as _, Command};
use schemars::JsonSchema;
use serde::Serialize;

use crate::help::{Help, Leaf};
use crate::parse::try_parse_to;
use crate::twins::assert_one_word_apart;
use crate::{Document, Page, Refused, Row, Sink, Tool, Unparsed, ViewFlags};

/// The name-shaped half of [`EMAIL`], which `Quoted` would print.
const NAME: &str = "zqxv";
/// An email-shaped word that the caller types where a name belongs.
const EMAIL: &str = "zqxv@example.org";

/// A tool with a global `--json` flag, a `people` group whose `add` takes
/// an email, a `--role` with possible values, a `--count` number, flags that
/// conflict, an option that needs `=`, a `--pair` of two values and a hidden
/// `--legacy` flag, whose `list` takes a filter and a page of at most 10,
/// and a hidden `purge` command.
fn tree() -> Command {
    let list = Page::<4, 10>::augment_args(Command::new("list").arg(Arg::new("filter")));
    Command::new("tool")
        .subcommand_required(true)
        .arg(
            Arg::new(ViewFlags::JSON_ID)
                .long("json")
                .global(true)
                .action(ArgAction::SetTrue),
        )
        .subcommand(
            Command::new("people")
                .subcommand_required(true)
                .subcommand(
                    Command::new("add")
                        .arg(Arg::new("email").required(true))
                        .arg(
                            Arg::new("role")
                                .long("role")
                                .value_parser(["admin", "reader"]),
                        )
                        .arg(
                            Arg::new("count")
                                .long("count")
                                .value_parser(clap::value_parser!(u8)),
                        )
                        .arg(Arg::new("sort").long("sort"))
                        .arg(
                            Arg::new("all")
                                .long("all")
                                .action(ArgAction::SetTrue)
                                .conflicts_with("only"),
                        )
                        .arg(Arg::new("only").long("only"))
                        .arg(Arg::new("tag").long("tag").require_equals(true))
                        .arg(Arg::new("pair").long("pair").num_args(2))
                        .arg(
                            Arg::new("legacy")
                                .long("legacy")
                                .hide(true)
                                .action(ArgAction::SetTrue),
                        ),
                )
                .subcommand(list),
        )
        .subcommand(Command::new("purge").hide(true))
}

/// Returns the refusal of `args` over `command` with `tool`, unprinted.
#[track_caller]
fn refused_by(command: Command, tool: &Tool, args: &[&str]) -> Refused {
    let mut sink = Sink::new(Vec::new(), Vec::new());
    match try_parse_to::<()>(&mut sink, command, tool, args) {
        Err(Unparsed::Refused(refused)) => refused,
        Err(Unparsed::Stopped(stop)) => unreachable!("{args:?} stopped with {}", stop.exit()),
        Ok(_) => unreachable!("{args:?} parsed"),
    }
}

/// Returns the refusal of `args` over [`tree`], unprinted.
#[track_caller]
fn refused(args: &[&str]) -> Refused {
    refused_by(tree(), &Tool::new(), args)
}

/// Returns what `refused` prints after `withhold_typed`, as text on
/// standard error followed by the JSON document on standard output, with
/// its message first.
fn withheld(refused: impl Fn() -> Refused) -> String {
    let message = refused().withhold_typed().message().to_owned();
    let mut text = Vec::new();
    let _ = refused()
        .withhold_typed()
        .as_json(false)
        .print_to(&mut Sink::new(Vec::new(), &mut text));
    let mut json = Vec::new();
    let _ = refused()
        .withhold_typed()
        .as_json(true)
        .print_to(&mut Sink::new(&mut json, Vec::new()));
    format!(
        "{message}\n{}{}",
        String::from_utf8(text).unwrap(),
        String::from_utf8(json).unwrap()
    )
}

/// Checks that the refusal of `args` over `command` with `tool` prints
/// neither [`NAME`] nor any part of [`EMAIL`] once it is withheld, and
/// returns what it printed.
#[track_caller]
fn withholds_by(command: impl Fn() -> Command, tool: &Tool, args: &[&str]) -> String {
    let printed = withheld(|| refused_by(command(), tool, args));
    for word in [NAME, "example"] {
        assert!(
            !printed.contains(word),
            "{args:?} printed {word}:\n{printed}"
        );
    }
    printed
}

/// Checks that the refusal of `args` over [`tree`] withholds the typed words,
/// as [`withholds_by`], and returns what it printed.
#[track_caller]
fn withholds(args: &[&str]) -> String {
    withholds_by(tree, &Tool::new(), args)
}

/// Checks that `args` names a refusal of the clap error kind `kind`.
#[track_caller]
fn kind_of(args: &[&str], kind: clap::error::ErrorKind) {
    assert_eq!(refused(args).error().map(clap::Error::kind), Some(kind));
}

#[test]
fn an_unknown_flag_s_refusal_withholds_the_typed_flag() {
    use clap::error::ErrorKind::UnknownArgument;
    for word in [NAME, EMAIL] {
        let flag = format!("--{word}");
        let args = ["tool", "people", "add", "a", &flag];
        kind_of(&args, UnknownArgument);

        let printed = withholds(&args);

        assert!(printed.contains("tool people add -h"), "{printed}");
    }
}

#[test]
fn an_unexpected_word_s_refusal_withholds_the_typed_word() {
    use clap::error::ErrorKind::UnknownArgument;
    for word in [NAME, EMAIL] {
        let args = ["tool", "people", "add", "a", word];
        kind_of(&args, UnknownArgument);

        withholds(&args);
    }
}

#[test]
fn an_unknown_subcommand_s_refusal_withholds_the_typed_word() {
    use clap::error::ErrorKind::InvalidSubcommand;
    for word in [NAME, EMAIL] {
        let args = ["tool", "people", word];
        kind_of(&args, InvalidSubcommand);

        let printed = withholds(&args);

        assert!(printed.contains("tool people -h"), "{printed}");
    }
}

#[test]
fn an_invalid_value_s_refusal_withholds_the_value_and_names_the_visible_possible_values() {
    use clap::error::ErrorKind::InvalidValue;
    for word in [NAME, EMAIL] {
        let args = ["tool", "people", "add", "a", "--role", word];
        kind_of(&args, InvalidValue);

        let printed = withholds(&args);

        assert!(
            printed.contains("the value of `--role` is not one that it takes"),
            "{printed}"
        );
        assert!(printed.contains("admin, reader"), "{printed}");
    }
}

#[test]
fn a_flag_given_no_value_is_refused_with_a_sentence_that_says_it_needs_one() {
    use clap::error::ErrorKind::InvalidValue;
    let role = ["tool", "people", "add", "a", "--role"];
    let sort = ["tool", "people", "add", "a", "--sort"];
    kind_of(&role, InvalidValue);
    kind_of(&sort, InvalidValue);

    let role = withheld(|| refused(&role));
    let sort = withheld(|| refused(&sort));

    assert!(
        role.contains("`--role` needs a value; possible values: admin, reader"),
        "{role}"
    );
    assert!(sort.contains("`--sort` needs a value\n"), "{sort}");
    for printed in [&role, &sort] {
        assert!(!printed.contains("is not one that it takes"), "{printed}");
    }
}

#[test]
fn a_hidden_flag_given_no_value_is_refused_without_its_name() {
    let command = || Command::new("tool").arg(Arg::new("secret").long("secret").hide(true));

    let printed = withheld(|| refused_by(command(), &Tool::new(), &["tool", "--secret"]));

    assert!(printed.contains("an argument needs a value"), "{printed}");
    assert!(!printed.contains("secret"), "{printed}");
}

#[test]
fn a_value_that_fails_validation_is_withheld_with_the_reason_that_quotes_it() {
    use clap::error::ErrorKind::ValueValidation;
    for word in [NAME, EMAIL] {
        let args = ["tool", "people", "add", "a", "--count", word];
        kind_of(&args, ValueValidation);

        let printed = withholds(&args);

        assert!(printed.contains("`--count`"), "{printed}");
    }
}

#[test]
fn a_flag_given_a_value_is_withheld_with_the_value() {
    use clap::error::ErrorKind::TooManyValues;
    for word in [NAME, EMAIL] {
        let flag = format!("--all={word}");
        let args = ["tool", "people", "add", "a", &flag];
        kind_of(&args, TooManyValues);

        let printed = withholds(&args);

        assert!(printed.contains("`--all`"), "{printed}");
    }
}

#[test]
fn a_conflict_s_refusal_withholds_the_typed_values_and_names_both_flags() {
    use clap::error::ErrorKind::ArgumentConflict;
    for word in [NAME, EMAIL] {
        let args = ["tool", "people", "add", word, "--all", "--only", word];
        kind_of(&args, ArgumentConflict);

        let printed = withholds(&args);

        assert!(
            printed.contains("`--all` cannot be used with `--only`"),
            "{printed}"
        );
    }
}

#[test]
fn a_repeated_option_s_refusal_withholds_its_values() {
    use clap::error::ErrorKind::ArgumentConflict;
    for word in [NAME, EMAIL] {
        let args = ["tool", "people", "add", "a", "--sort", word, "--sort", word];
        kind_of(&args, ArgumentConflict);

        let printed = withholds(&args);

        assert!(
            printed.contains("`--sort` cannot be used more than once"),
            "{printed}"
        );
    }
}

#[test]
fn an_option_without_its_equals_sign_is_withheld_with_its_value() {
    use clap::error::ErrorKind::NoEquals;
    for word in [NAME, EMAIL] {
        let args = ["tool", "people", "add", "a", "--tag", word];
        kind_of(&args, NoEquals);

        let printed = withholds(&args);

        assert!(printed.contains("`--tag`"), "{printed}");
    }
}

#[test]
fn a_wrong_number_of_values_is_withheld_with_the_values() {
    use clap::error::ErrorKind::WrongNumberOfValues;
    for word in [NAME, EMAIL] {
        let args = ["tool", "people", "add", "a", "--pair", word];
        kind_of(&args, WrongNumberOfValues);

        let printed = withholds(&args);

        assert!(printed.contains("`--pair`"), "{printed}");
    }
}

#[test]
fn a_missing_argument_s_refusal_names_the_declared_argument() {
    use clap::error::ErrorKind::MissingRequiredArgument;
    for word in [NAME, EMAIL] {
        let args = ["tool", "people", "add", "--sort", word];
        kind_of(&args, MissingRequiredArgument);

        let printed = withholds(&args);

        assert!(printed.contains("`<email>`"), "{printed}");
    }
}

#[test]
fn a_limit_above_its_bound_offers_no_call_that_repeats_the_typed_words() {
    for word in [NAME, EMAIL] {
        let args = ["tool", "people", "list", word, "--limit", "11"];
        let plain = format!("{:?}", refused(&args).recovery());
        assert!(plain.contains(word), "{plain}");

        let printed = withholds(&args);

        assert!(printed.contains("at most 10"), "{printed}");
        assert!(printed.contains("tool people list -h"), "{printed}");
    }
}

/// A person, the row of the `people list` document.
#[derive(Serialize, JsonSchema)]
struct Person {
    /// The person's name.
    name: String,
}

impl Row for Person {
    const COLUMNS: &'static [&'static str] = &["name"];
}

/// The document that `people list` prints.
const PEOPLE: Document<Vec<Person>> = Document::new("tool", "people", 1, "The people.");

/// A tool record whose `list` leaf prints [`PEOPLE`].
const DOCUMENTED: Tool =
    Tool::new().help(Help::new().leaves(&[Leaf::new(&["list"]).document(PEOPLE)]));

/// A tool whose root flattens the view flags and whose `list` prints
/// [`PEOPLE`].
fn viewed() -> Command {
    ViewFlags::augment_args(Command::new("tool")).subcommand(Command::new("list"))
}

#[test]
fn an_unknown_field_s_refusal_withholds_the_typed_field_and_names_the_valid_ones() {
    for word in [NAME, EMAIL] {
        let args = ["tool", "list", "--fields", word];
        assert_one_word_apart(&args, &["tool", "list", "--fields", "name"]);
        let plain = refused_by(viewed(), &DOCUMENTED, &args);
        assert!(plain.message().contains(word), "{}", plain.message());

        let printed = withholds_by(viewed, &DOCUMENTED, &args);

        assert!(printed.contains("use the valid fields: name"), "{printed}");
    }
}

#[test]
fn a_flag_that_clap_suggests_is_still_named_after_the_typed_words_are_withheld() {
    let printed = withheld(|| refused(&["tool", "people", "add", "a", "--srot"]));

    assert!(
        printed.contains("a similar argument exists: `--sort`"),
        "{printed}"
    );
    assert!(!printed.contains("--srot"), "{printed}");
}

#[test]
fn a_hidden_flag_that_clap_suggests_is_not_named() {
    let printed = withheld(|| refused(&["tool", "people", "add", "a", "--legacx"]));

    assert!(!printed.contains("legac"), "{printed}");
}

#[test]
fn a_subcommand_that_clap_suggests_is_still_named_after_the_typed_words_are_withheld() {
    let printed = withheld(|| refused(&["tool", "people", "ad"]));

    assert!(
        printed.contains("a similar subcommand exists: `add`"),
        "{printed}"
    );
}

#[test]
fn a_hidden_subcommand_that_clap_suggests_is_not_named() {
    let printed = withheld(|| refused(&["tool", "purg"]));

    assert!(!printed.contains("purg"), "{printed}");
}

#[test]
fn a_withheld_refusal_keeps_its_code_exit_and_usage_line_and_drops_the_typed_fields() {
    let args = ["tool", "people", "add", "a", "--role", EMAIL];
    let plain = refused(&args);
    let usage = "usage: tool people add <email>";
    let fields = |refused: Refused| {
        let mut json = Vec::new();
        let _ = refused
            .as_json(true)
            .print_to(&mut Sink::new(&mut json, Vec::new()));
        let document: serde_json::Value = serde_json::from_slice(&json).unwrap();
        document["fields"].clone()
    };

    let withheld = refused(&args).withhold_typed();

    assert_eq!(
        (withheld.code(), withheld.exit(), withheld.recovery()),
        (plain.code(), plain.exit(), plain.recovery())
    );
    assert_eq!(withheld.culprit(), None);
    let unknown = ["tool", "people", "add", "a", "--zqxv"];
    assert!(self::withheld(|| refused(&unknown)).contains(usage));
    assert_eq!(fields(plain)["value"], EMAIL);
    assert_eq!(fields(withheld), serde_json::Value::Null);
}
