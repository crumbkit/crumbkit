//! Tests for `recoveries/message-value`, which finds a failure whose
//! message holds a value that the caller gave, or a path, that no field
//! carries.

use clap::{Arg, Command};
use crumbkit::Tool;
use snapbox::Assert;
use snapbox::assert::Action;

use super::{CODES, NOT_FOUND, OTHERS, Setup, run};
use crate::allow::{Allow, Rule};
use crate::examples::Examples;
use crate::failures::FailureReader;
use crate::recoveries::{Failing, Recoveries, check};
use crate::testing::panic_message;
use crate::{ReadFailure, RecoveryStep};

/// The tool's command tree: `tool books show <ID>...` and `tool books list`
/// with `--author <NAME>` and `--format <FORMAT>`, whose values are `table`
/// and `lines`.
fn tree() -> Command {
    Command::new("tool").subcommand(
        Command::new("books")
            .subcommand(Command::new("show").arg(Arg::new("id").num_args(1..)))
            .subcommand(
                Command::new("list")
                    .arg(Arg::new("author").long("author"))
                    .arg(
                        Arg::new("format")
                            .long("format")
                            .value_parser(["table", "lines"]),
                    ),
            ),
    )
}

/// Returns the line of a `tool::books::not_found` failure document with
/// `message`, `fields`, a JSON object, and a retry.
fn document(message: &str, fields: &str) -> String {
    format!(
        r#"{{"schema":"tool/failure/v1","code":"tool::books::not_found","message":"{message}","fields":{fields},"recovery":{{"kind":"retry"}}}}"#
    )
}

/// Returns the panic message of the check of a tool whose command line
/// `words` fails with `tool::books::not_found`, the message `message` and
/// the fields `fields`, with the opt-outs `allow`, or `None` when it passes.
fn checked(words: &[&str], message: &str, fields: &str, allow: &[Allow]) -> Option<String> {
    let line = format!("{} --json", words.join(" "));
    let out = document(message, fields);
    let setup = Setup::new(
        "recoveries-message",
        &[(line.as_str(), 1, out.as_str(), "")],
    );
    check_setup(&setup, words, allow, None)
}

/// Returns the panic message of the check of `setup`'s tool, which starts
/// with `words`, with the opt-outs `allow` and the reader `reader`.
fn check_setup(
    setup: &Setup,
    words: &[&str],
    allow: &[Allow],
    reader: Option<&dyn FailureReader>,
) -> Option<String> {
    let starts = [Failing::new(NOT_FOUND, words)];
    let mut examples = Examples::new(&setup.script, "").allow(allow);
    if let Some(reader) = reader {
        examples = examples.failure_reader(reader);
    }
    let recoveries = Recoveries::new(examples, CODES)
        .starts(&starts)
        .unprovoked(OTHERS);
    panic_message(|| {
        check(
            &tree(),
            &Tool::new(),
            &recoveries,
            &setup.golden(),
            &Assert::new().action(Action::Overwrite),
        );
    })
}

/// The problem that the start `line` reports for `what`, such as
/// "the value `emma`", in the message `message`.
fn finding(line: &str, message: &str, what: &str) -> String {
    format!(
        "{line}: the start fails with tool::books::not_found, whose message \"{message}\" \
         holds {what}, which no field carries, so an agent must read it out of the text. \
         Failure::fields, or field(name = ..) in #[derive(Failure)], can carry it, or an \
         opt-out from `recoveries/message-value` names `{}` with a reason",
        line.rsplit_once(' ').map_or(line, |(command, _)| command)
    )
}

/// Returns `findings` under the check's heading.
fn report(findings: &[String]) -> String {
    format!(
        "the tool's recoveries break crumbkit's recovery rules:\n{}",
        findings.join("\n")
    )
}

#[test]
fn an_argument_the_caller_gave_in_the_message_with_no_field_fails_naming_the_code_and_value() {
    let message = "the catalogue has no book emma";

    assert_eq!(
        checked(&["books", "show", "emma"], message, "{}", &[]),
        Some(report(&[finding(
            "tool books show emma",
            message,
            "the value `emma`"
        )]))
    );
}

#[test]
fn a_flag_value_in_the_message_with_no_field_fails() {
    let message = "no book is by Austen.";

    let found = checked(&["books", "list", "--author", "Austen"], message, "{}", &[]).unwrap();

    assert!(found.contains("holds the value `Austen`"), "{found}");
    assert!(
        found.contains("names `tool books list` with a reason"),
        "{found}"
    );
}

#[test]
fn a_path_in_the_message_with_no_field_fails() {
    let message = "cannot read /srv/books/catalogue.toml: it is gone";

    let found = checked(&["books", "show", "emma"], message, r#"{"id":"emma"}"#, &[]).unwrap();

    assert!(
        found.contains("holds the path `/srv/books/catalogue.toml`"),
        "{found}"
    );
}

#[test]
fn a_relative_path_with_a_file_extension_fails_and_one_without_passes() {
    let fields = r#"{"id":"emma"}"#;

    let found = checked(
        &["books", "show", "emma"],
        "cannot read data/books.toml",
        fields,
        &[],
    )
    .unwrap();

    assert!(
        found.contains("holds the path `data/books.toml`"),
        "{found}"
    );
    assert_eq!(
        checked(
            &["books", "show", "emma"],
            "cannot read src/books",
            fields,
            &[]
        ),
        None
    );
}

#[test]
fn a_value_that_a_field_holds_as_text_or_as_a_number_passes() {
    assert_eq!(
        checked(
            &["books", "show", "emma"],
            "the catalogue has no book emma",
            r#"{"id":"emma"}"#,
            &[]
        ),
        None
    );
    assert_eq!(
        checked(
            &["books", "show", "17"],
            "the catalogue has no book 17.",
            r#"{"id":17}"#,
            &[]
        ),
        None
    );
}

#[test]
fn a_value_inside_a_list_or_an_object_field_passes() {
    assert_eq!(
        checked(
            &["books", "show", "emma", "persuasion"],
            "the catalogue has no book emma or persuasion",
            r#"{"missing":[{"id":"emma"},{"id":"persuasion"}]}"#,
            &[]
        ),
        None
    );
}

#[test]
fn a_url_and_a_value_that_is_not_in_the_message_pass() {
    assert_eq!(
        checked(
            &["books", "show", "emma"],
            "the catalogue at https://example.com/books/list.json has no such book",
            "{}",
            &[]
        ),
        None
    );
}

#[test]
fn a_field_s_path_that_holds_a_space_passes() {
    assert_eq!(
        checked(
            &["books", "show", "emma"],
            "cannot read /srv/my books/catalogue.toml",
            r#"{"id":"emma","path":"/srv/my books/catalogue.toml"}"#,
            &[]
        ),
        None
    );
}

#[test]
fn a_file_and_line_with_both_fields_passes() {
    let message = "./books.toml:12: the entry has no title";

    assert_eq!(
        checked(
            &["books", "show", "emma"],
            message,
            r#"{"id":"emma","file":"./books.toml","line":12}"#,
            &[]
        ),
        None
    );
    let found = checked(
        &["books", "show", "emma"],
        message,
        r#"{"id":"emma","line":12}"#,
        &[],
    )
    .unwrap();
    assert!(found.contains("holds the path `./books.toml`"), "{found}");
}

#[test]
fn a_relative_path_with_a_line_number_and_no_field_fails_naming_the_path_alone() {
    let found = checked(
        &["books", "show", "emma"],
        "data/books.toml:12: bad line",
        r#"{"id":"emma"}"#,
        &[],
    )
    .unwrap();
    assert!(
        found.contains("holds the path `data/books.toml`"),
        "{found}"
    );
}

#[test]
fn an_absolute_path_with_a_line_and_column_and_no_field_fails_naming_the_path_alone() {
    let found = checked(
        &["books", "show", "emma"],
        "/srv/books.toml:12:5: bad line",
        r#"{"id":"emma"}"#,
        &[],
    )
    .unwrap();
    assert!(
        found.contains("holds the path `/srv/books.toml`"),
        "{found}"
    );
}

#[test]
fn and_or_and_a_media_type_are_no_path() {
    assert_eq!(
        checked(
            &["books", "show", "emma"],
            "give a title and/or an author, as application/json",
            r#"{"id":"emma"}"#,
            &[]
        ),
        None
    );
}

#[test]
fn a_value_of_an_argument_with_a_fixed_set_of_values_passes() {
    assert_eq!(
        checked(
            &["books", "list", "--format", "table"],
            "the catalogue cannot print a table",
            "{}",
            &[]
        ),
        None
    );
}

#[test]
fn a_value_that_is_only_part_of_a_word_passes() {
    assert_eq!(
        checked(
            &["books", "show", "emma"],
            "the catalogue holds emmas and dilemmas only",
            "{}",
            &[]
        ),
        None
    );
}

#[test]
fn the_message_of_a_failure_with_a_crumbkit_code_is_not_read() {
    let show = document("no book emma", r#"{"id":"emma"}"#).replace(
        r#"{"kind":"retry"}"#,
        &run("tool books list --author Austen"),
    );
    let declined = r#"{"schema":"tool/failure/v1","code":"tool::confirmation::declined","message":"Austen declined /srv/books.toml","recovery":{"kind":"retry"}}"#;
    let setup = Setup::new(
        "recoveries-message-crumbkit",
        &[
            ("books show emma --json", 1, show.as_str(), ""),
            ("books list --author Austen --json", 1, declined, ""),
        ],
    );

    assert_eq!(
        check_setup(&setup, &["books", "show", "emma"], &[], None),
        None
    );
}

#[test]
fn a_step_that_fails_with_a_value_in_its_message_is_named_in_the_problem() {
    let show = document("no book emma", r#"{"id":"emma"}"#).replace(
        r#"{"kind":"retry"}"#,
        &run("tool books list --author Austen"),
    );
    let list = document("no book is by Austen", "{}");
    let setup = Setup::new(
        "recoveries-message-step",
        &[
            ("books show emma --json", 1, show.as_str(), ""),
            ("books list --author Austen --json", 1, list.as_str(), ""),
        ],
    );

    let found = check_setup(&setup, &["books", "show", "emma"], &[], None).unwrap();

    assert!(
        found.contains(
            "tool books show emma: the step `tool books list --author Austen` fails with tool::books::not_found, whose message \"no book is by Austen\" holds the value `Austen`"
        ),
        "{found}"
    );
}

/// A reader of a line such as `ERR tool::books::not_found` on standard
/// error, which passes no message.
struct NoMessage;

impl FailureReader for NoMessage {
    fn read(&self, _out: &str, err: &str) -> Vec<ReadFailure> {
        err.strip_prefix("ERR ")
            .map(|code| ReadFailure::new(code.trim().to_owned(), vec![RecoveryStep::Retry]))
            .into_iter()
            .collect()
    }
}

#[test]
fn a_reader_that_passes_no_message_fails_and_says_to_pass_it() {
    let setup = Setup::new(
        "recoveries-message-reader",
        &[(
            "books show emma --json",
            1,
            "",
            "ERR tool::books::not_found",
        )],
    );

    assert_eq!(
        check_setup(&setup, &["books", "show", "emma"], &[], Some(&NoMessage)).as_deref(),
        Some(
            "the tool's recoveries break crumbkit's recovery rules:\n\
             tool books show emma: the start fails with tool::books::not_found, and the check \
             cannot read its message, so it cannot tell whether the message holds a value that \
             no field carries. A failure reader passes the message with \
             ReadFailure::with_message, or an opt-out from `recoveries/message-value` names \
             `tool books show` with a reason"
        )
    );
}

#[test]
fn an_opt_out_that_names_the_failing_command_excuses_the_value_and_a_stale_one_fails() {
    let allow = [Allow::new(
        Rule::MessageValue,
        "books show",
        "The id moves into a field in the next release.",
    )];

    assert_eq!(
        checked(&["books", "show", "emma"], "no book emma", "{}", &allow),
        None
    );
    assert_eq!(
        checked(&["books", "show", "emma"], "no such book", "{}", &allow).as_deref(),
        Some(
            "the tool's recoveries break crumbkit's recovery rules:\n\
             the opt-out from `recoveries/message-value` for `tool books show` excuses no problem, so it is stale"
        )
    );
}
