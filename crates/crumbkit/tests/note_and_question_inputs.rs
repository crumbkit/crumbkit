//! A note takes every argument that `Into<String>` accepts, and a question
//! takes every argument that coerces to `&str`, as they did in crumbkit
//! 0.6.10. Each such argument prints as one line.

use std::borrow::Cow;
use std::ops::Deref;
use std::rc::Rc;
use std::sync::Arc;

use clap::{Parser, Subcommand};
use crumbkit::{Batch, Error, Lines, Listing, Prose, Row, Run, Sink, Tool, Yes};
use schemars::JsonSchema;
use serde::Serialize;

/// A book that a listing holds.
#[derive(Serialize, JsonSchema)]
struct Book {
    /// The book's id.
    id: u32,
}

impl Row for Book {
    const COLUMNS: &'static [&'static str] = &["id"];
}

/// A tool's own name type, which converts into a `String`.
#[derive(Clone)]
struct Shelf(&'static str);

impl From<Shelf> for String {
    fn from(shelf: Shelf) -> Self {
        shelf.0.to_owned()
    }
}

/// A tool's own text type, which dereferences to `str`.
struct Question(String);

impl Deref for Question {
    type Target = str;

    fn deref(&self) -> &str {
        &self.0
    }
}

/// A tool whose `remove` command takes `--yes`.
#[derive(Parser)]
#[command(name = "tool")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

/// The commands of [`Cli`].
#[derive(Subcommand)]
enum Commands {
    /// Removes a book.
    Remove {
        #[command(flatten)]
        yes: Yes,
    },
}

/// Returns the run and the `--yes` of `tool remove`, followed by `words`,
/// or `None` when the line does not parse.
fn remove(words: &[&str]) -> Option<(Run, Yes)> {
    let args = ["tool", "remove"].iter().chain(words);
    let mut sink = Sink::new(Vec::new(), Vec::new());
    let (cli, run) = crumbkit::parse_to::<Cli>(&mut sink, &Tool::new(), args).ok()?;
    let Commands::Remove { yes } = cli.command;
    Some((run, yes))
}

/// Returns what `confirm_to` writes for `question` at a terminal whose
/// person answers yes, or `None` when it does not proceed.
fn asked(question: &str) -> Option<String> {
    let (mut run, yes) = remove(&[])?;
    let mut err = Vec::new();
    let mut sink = Sink::with_input(Vec::new(), &mut err, &b"y\n"[..], true);
    run.confirm_to(&mut sink, yes, question).ok()?;
    String::from_utf8(err).ok()
}

/// Returns the note of a listing, a long note, a batch and a prose result
/// that each take `note`, after checking that the four agree.
fn noted<T: Into<String> + Clone>(note: T) -> Option<String> {
    let listing = Listing::new(Vec::<Book>::new(), 0).note(note.clone());
    let long = Listing::new(Vec::<Book>::new(), 0).long_note(note.clone());
    let batch: Batch<Book, Error> = Batch::new(&["books", "show"], "ids", &[1]).note(note.clone());
    let prose: Prose<&str> = Prose::new("Two books.").note(note);
    assert_eq!(listing.get_note(), batch.get_note());
    assert_eq!(listing.get_note(), prose.get_note());
    drop(long);
    listing.get_note().map(str::to_owned)
}

#[test]
fn a_note_takes_every_argument_that_converts_into_a_string_as_one_line() {
    let one = Some("one\\ntwo".to_owned());
    let mut text = String::from("one\ntwo");

    assert_eq!(noted("one\ntwo"), one);
    assert_eq!(noted(String::from("one\ntwo")), one);
    assert_eq!(noted(&String::from("one\ntwo")), one);
    assert_eq!(noted(Box::<str>::from("one\ntwo")), one);
    assert_eq!(noted(Cow::Borrowed("one\ntwo")), one);
    assert_eq!(noted(Cow::<str>::Owned("one\ntwo".to_owned())), one);
    assert_eq!(noted('x'), Some("x".to_owned()));
    assert_eq!(noted(Shelf("one\ntwo")), one);

    // `&mut str` is not `Clone`, so it goes to each builder once.
    let listing = Listing::new(Vec::<Book>::new(), 0).note(text.as_mut_str());
    let long = Listing::new(Vec::<Book>::new(), 0).long_note(text.as_mut_str());
    let batch: Batch<Book, Error> =
        Batch::new(&["books", "show"], "ids", &[1]).note(text.as_mut_str());
    let prose: Prose<&str> = Prose::new("Two books.").note(text.as_mut_str());
    drop(long);
    assert_eq!(listing.get_note(), one.as_deref());
    assert_eq!(batch.get_note(), one.as_deref());
    assert_eq!(prose.get_note(), one.as_deref());
}

#[test]
fn a_note_takes_lines_as_a_list() {
    let listing = Listing::new(Vec::<Book>::new(), 0).note(Lines::new(["one", "two"]));

    assert_eq!(listing.get_note(), Some("one\ntwo"));
}

#[test]
fn a_question_takes_every_argument_that_coerces_to_a_str_as_one_line() {
    let asked_once = Some("Remove one\\ntwo? [y/N] ".to_owned());
    let text = "Remove one\ntwo?";
    let mut owned = String::from(text);

    assert_eq!(asked(text), asked_once);
    assert_eq!(asked(&String::from(text)), asked_once);
    assert_eq!(asked(&format!("Remove {}?", "one\ntwo")), asked_once);
    let mutable: &mut String = &mut owned;
    assert_eq!(asked(mutable), asked_once);
    assert_eq!(asked(owned.as_mut_str()), asked_once);
    let twice: &&str = &text;
    assert_eq!(asked(twice), asked_once);
    assert_eq!(asked(&Box::<str>::from(text)), asked_once);
    assert_eq!(asked(&Box::new(String::from(text))), asked_once);
    assert_eq!(asked(&Cow::Borrowed(text)), asked_once);
    assert_eq!(asked(&Rc::<str>::from(text)), asked_once);
    assert_eq!(asked(&Arc::<str>::from(text)), asked_once);
    assert_eq!(asked(&Question(text.to_owned())), asked_once);
    assert_eq!(asked(owned.as_ref()), asked_once);
}

#[test]
fn confirm_takes_every_argument_that_coerces_to_a_str() {
    let text = String::from("Remove one?");
    let twice: &&str = &"Remove one?";
    let confirm = |question: &dyn Fn(&mut Run, Yes) -> Result<(), Error>| {
        let (mut run, yes) = remove(&["--yes"]).unwrap();
        assert!(question(&mut run, yes).is_ok());
    };

    confirm(&|run, yes| run.confirm(yes, "Remove one?"));
    confirm(&|run, yes| run.confirm(yes, &text));
    confirm(&|run, yes| run.confirm(yes, &format!("Remove {}?", "one")));
    confirm(&|run, yes| run.confirm(yes, &Cow::Borrowed("Remove one?")));
    confirm(&|run, yes| run.confirm(yes, &Box::<str>::from("Remove one?")));
    confirm(&|run, yes| run.confirm(yes, twice));
    confirm(&|run, yes| run.confirm(yes, &Question(text.clone())));
    confirm(&|run, yes| run.confirm(yes, text.as_ref()));
}

#[test]
fn a_question_takes_lines_as_a_list() {
    let (mut run, yes) = remove(&[]).unwrap();
    let mut err = Vec::new();
    let mut sink = Sink::with_input(Vec::new(), &mut err, &b"y\n"[..], true);

    run.confirm_lines_to(
        &mut sink,
        yes,
        Lines::new(["Remove one?", "It has two books."]),
    )
    .unwrap();

    assert_eq!(
        String::from_utf8(err).unwrap(),
        "Remove one?\nIt has two books. [y/N] "
    );
}
