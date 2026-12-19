//! `help::quote`, and the command line of a recovery filled with every value
//! of a field, read back through the shells that `quote` serves: sh, bash,
//! zsh and fish, with crumbkit-test's `check_shell_words`.
//!
//! sh always runs. A shell that is not installed is left out, unless
//! `CRUMBKIT_EVERY_SHELL` is set, as the `crumbkit` job of CI sets it after
//! it installs zsh and fish.
#![cfg(unix)]

use std::fmt;

use clap::{Parser, Subcommand};
use crumbkit::help::quote;
use crumbkit::{
    Call, Code, Document, Failure, Field, FieldValue, Recovery, Row, Sink, Tool, ViewFlags,
};
use crumbkit_test::check_shell_words;
use proptest::prelude::*;
use schemars::JsonSchema;
use serde::Serialize;

/// Values that hold the characters which a shell gives a meaning.
const VALUES: &[&str] = &[
    "",
    "plain",
    "--fields=title,year",
    "Jane Austen",
    "Ceres's",
    "'",
    "''",
    "'quoted'",
    r"a'\b",
    r"a\nb",
    "a;two words",
    r"';two words;'",
    "$(two words)",
    "`two words`",
    "$HOME",
    "${HOME}",
    "(two words)",
    "a|b&c<d>e",
    "{a,b}",
    "*",
    "[a-z]?",
    "~",
    "#one",
    "a!b",
    r"a\b!c",
    "=",
    "a=ls",
    "%",
    "50%",
    "^a",
    "\"double\"",
    r#"\"$HOME\""#,
    "Brontë 書",
];

/// Returns a command line of `words`, each quoted.
fn line(words: &[&str]) -> String {
    words
        .iter()
        .map(|word| quote(word))
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn each_value_reads_back_as_one_word_in_sh_bash_zsh_and_fish() {
    let cases: Vec<(String, [&str; 3])> = VALUES
        .iter()
        .map(|value| {
            let words = ["before", value, "after"];
            (line(&words), words)
        })
        .collect();

    check_shell_words(
        &cases
            .iter()
            .map(|(line, words)| (line.as_str(), &words[..]))
            .collect::<Vec<_>>(),
    );
}

proptest! {
    // Each case starts five shells, so each holds many words in place of
    // many cases.
    #![proptest_config(ProptestConfig::with_cases(48))]

    /// `\PC` is every character outside the Unicode categories of control,
    /// format, private-use, surrogate and unassigned characters, and the
    /// first form holds any of them except `\`. The second form holds mostly
    /// characters that a shell gives a meaning. No word starts with `=` or
    /// `%`.
    #[test]
    fn printable_words_read_back_unchanged_in_sh_bash_zsh_and_fish(
        words in prop::collection::vec(
            prop_oneof![r"[\PC&&[^\\]]{0,12}", r#"['"=%$!~#;&|<>(){}*?`a-c -]{0,12}"#]
                .prop_filter("a word that starts with = or %", |word| {
                    !word.starts_with(['=', '%'])
                }),
            1..40,
        ),
    ) {
        let words: Vec<&str> = words.iter().map(String::as_str).collect();
        check_shell_words(&[(&line(&words), &words)]);
    }
}

/// A tool whose `show` command takes ids.
#[derive(Parser)]
#[command(name = "tool")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
    #[command(flatten)]
    view: ViewFlags,
}

/// The commands of [`Cli`].
#[derive(Subcommand)]
enum Commands {
    /// Shows the books with the ids.
    Show {
        /// The ids of the books.
        #[arg(required = true)]
        ids: Vec<String>,
    },
}

/// A book that `show` prints.
#[derive(Serialize, JsonSchema)]
struct Book {
    /// The book's id.
    id: u32,
}

impl Row for Book {
    const COLUMNS: &'static [&'static str] = &["id"];
}

/// The document of `tool show`.
const BOOKS: Document<Vec<Book>> = Document::new("tool", "books", 1, "The books.");

/// The code of [`LeftOut`].
const LEFT_OUT: Code<'static> = Code::from_spelling("tool::books::left_out");

/// A failure whose recovery runs `show` with every value of its `left_out`
/// field, which holds the value it names.
#[derive(Debug)]
struct LeftOut(FieldValue<'static>);

impl fmt::Display for LeftOut {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("some books were left out")
    }
}

impl std::error::Error for LeftOut {}

impl Failure for LeftOut {
    fn code(&self) -> Code<'_> {
        LEFT_OUT
    }

    fn recovery(&self) -> Recovery {
        Recovery::Run(Call::new(&["show"]).all("ids", "left_out"))
    }

    fn fields(&self) -> Vec<Field<'_>> {
        vec![Field::new("left_out", self.0.clone())]
    }
}

/// Returns what `tool show 1` with `flags` prints on standard output and
/// standard error when it fails with a `left_out` field that holds `value`,
/// or `None` when the line does not parse or the output is not UTF-8.
fn failed(flags: &[&str], value: FieldValue<'static>) -> Option<(String, String)> {
    let args = ["tool", "show", "1"].iter().chain(flags);
    let mut out = Vec::new();
    let mut err = Vec::new();
    let mut sink = Sink::new(&mut out, &mut err);
    let (_, run) = crumbkit::parse_to::<Cli>(&mut sink, &Tool::new(), args).ok()?;
    crumbkit::finish_to(&mut sink, run, BOOKS, Err::<Vec<Book>, _>(LeftOut(value)));
    Some((String::from_utf8(out).ok()?, String::from_utf8(err).ok()?))
}

/// Returns the command line of the `help:` line in `err`, or `None` when
/// that line names no command.
fn help_command(err: &str) -> Option<&str> {
    err.lines()
        .find_map(|line| line.strip_prefix("  help:  run `"))
        .and_then(|line| line.strip_suffix('`'))
}

/// Returns the words that `value` stands for in a filled call, `tool show`
/// and then each item: text as it is, and any other value as its JSON.
fn filled_words(value: &FieldValue<'_>) -> Vec<String> {
    let items = match value {
        FieldValue::List(items) => items.iter().collect(),
        other => vec![other],
    };
    let words = items.into_iter().map(|item| match item {
        FieldValue::Text(text) => text.to_string(),
        other => serde_json::to_string(other).unwrap_or_default(),
    });
    ["tool", "show"]
        .map(str::to_owned)
        .into_iter()
        .chain(words)
        .collect()
}

/// Reads the command line in `err` back through the shells, when there is
/// one, against the words of `value`.
fn check_filled(err: &str, value: &FieldValue<'_>) {
    if let Some(line) = help_command(err) {
        let words = filled_words(value);
        let words: Vec<&str> = words.iter().map(String::as_str).collect();
        check_shell_words(&[(line, &words)]);
    }
}

#[test]
fn a_call_filled_with_text_numbers_booleans_and_null_holds_each_value_as_one_word() {
    let value = FieldValue::List(vec![
        "Mars".into(),
        "$(two words)".into(),
        "Jane Austen".into(),
        4_u32.into(),
        true.into(),
        FieldValue::Null,
    ]);

    let (_, err) = failed(&[], value.clone()).unwrap();

    assert!(help_command(&err).is_some(), "{err}");
    check_filled(&err, &value);
}

#[test]
fn a_call_filled_with_an_object_or_a_list_inside_the_list_prints_no_command_and_json_keeps_the_call()
 {
    let values = [
        FieldValue::List(vec![
            FieldValue::object([("name", "Mars")]),
            FieldValue::list(["Ceres"]),
        ]),
        FieldValue::object([("name", "Mars")]),
        FieldValue::List(vec!["plain".into(), FieldValue::list(["Mars", "Ceres"])]),
    ];

    for value in values {
        let (_, err) = failed(&[], value.clone()).unwrap();
        assert!(help_command(&err).is_none(), "{err}");

        let (out, _) = failed(&["--json"], value).unwrap();
        assert!(
            out.contains(r#""call":"tool show <IDS>...","all":"left_out""#),
            "{out}"
        );
    }
}

/// Values that hold a backslash before a quote, before another backslash or
/// at the end, or that start with `=` or `%`.
const BACKSLASH_AND_SIGN_VALUES: &[&str] = &[
    r"\",
    r"\\",
    r"C:\books\",
    r"a\'b",
    r"\'",
    r"'\",
    r"a\';two words;#",
    r"a\\';two words;#",
    "=ls",
    "%self",
];

#[test]
fn each_value_with_a_backslash_or_a_leading_sign_reads_back_as_one_word_in_sh_bash_zsh_and_fish() {
    let cases: Vec<(String, [&str; 3])> = BACKSLASH_AND_SIGN_VALUES
        .iter()
        .map(|value| {
            let words = ["before", value, "after"];
            (line(&words), words)
        })
        .collect();

    check_shell_words(
        &cases
            .iter()
            .map(|(line, words)| (line.as_str(), &words[..]))
            .collect::<Vec<_>>(),
    );
}

proptest! {
    // Each case starts five shells, so each holds many words in place of
    // many cases.
    #![proptest_config(ProptestConfig::with_cases(48))]

    /// `\PC` is every character outside the Unicode categories of control,
    /// format, private-use, surrogate and unassigned characters. The second
    /// form holds mostly characters that a shell gives a meaning.
    #[test]
    fn every_printable_word_reads_back_unchanged_in_sh_bash_zsh_and_fish(
        words in prop::collection::vec(
            prop_oneof![r"\PC{0,12}", r#"[\\'"=%$!~#;&|<>(){}*?`a-c -]{0,12}"#],
            1..40,
        ),
    ) {
        let words: Vec<&str> = words.iter().map(String::as_str).collect();
        check_shell_words(&[(&line(&words), &words)]);
    }
}

#[test]
fn a_call_filled_with_a_backslash_before_a_quote_holds_the_value_as_one_word() {
    let value = FieldValue::List(vec![
        "Mars".into(),
        "$(two words)".into(),
        r"a\';two words;#".into(),
        4_u32.into(),
        true.into(),
        FieldValue::Null,
    ]);

    let (_, err) = failed(&[], value.clone()).unwrap();

    assert!(help_command(&err).is_some(), "{err}");
    check_filled(&err, &value);
}

#[test]
fn a_call_filled_with_an_object_or_a_list_of_words_with_spaces_prints_no_command_and_json_keeps_the_call()
 {
    let object = FieldValue::object([("$(two words) one", FieldValue::from("a b"))]);
    let values = [
        FieldValue::List(vec![
            FieldValue::object([("name", "$(two words) one")]),
            FieldValue::list(["a b"]),
        ]),
        object,
        FieldValue::List(vec!["plain".into(), FieldValue::list(["a b", "c"])]),
    ];

    for value in values {
        let (_, err) = failed(&[], value.clone()).unwrap();
        check_filled(&err, &value);
        assert!(help_command(&err).is_none(), "{err}");

        let (out, _) = failed(&["--json"], value).unwrap();
        assert!(
            out.contains(r#""call":"tool show <IDS>...","all":"left_out""#),
            "{out}"
        );
    }
}
