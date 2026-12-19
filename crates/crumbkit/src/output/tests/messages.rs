//! A table over every kind of message: a value with a line feed, an escape
//! character and a line separator prints each of them as its escape
//! (ADR-0271).

use std::fmt;
use std::io;

use clap::CommandFactory as _;

use super::{Cli, PLANET_LISTING, Planet, parse_against};
use crate::output::respond::respond;
use crate::parse::pick::echo;
use crate::printable::is_escaped;
use crate::sink::role::{Deliver as _, Message, Recorded, Role};
use crate::{Code, Failure, Field, Listing, Recovery, Sink, Tool, Yes};

/// Every kind of message. [`printed`] matches on the kind without a
/// wildcard, so a new kind does not compile without a case there.
const KINDS: [Message; 9] = [
    Message::Refusal,
    Message::RefusalHelp,
    Message::Failure,
    Message::Note,
    Message::DebugWarning,
    Message::DryRun,
    Message::Prompt,
    Message::Echo,
    Message::FailedWrite,
];

/// The value that each message prints where it takes one.
const TITLE: &str = "Emma\nby\u{1b}[1m Jane\u{2028}Austen";

/// The separator of [`TITLE`] as a message prints it. A refusal shows clap's
/// wording, which holds the value's words without its line feed.
const SEPARATOR: &str = r"Jane\u{2028}Austen";

/// A failure whose every text is [`TITLE`].
#[derive(Debug)]
struct Lost;

impl fmt::Display for Lost {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(TITLE)
    }
}

impl std::error::Error for Lost {}

const LOST: Code<'static> = Code::from_spelling("shelf::books::lost");

impl Failure for Lost {
    fn code(&self) -> Code<'_> {
        LOST
    }

    fn recovery(&self) -> Recovery {
        Recovery::Hint(TITLE.to_owned())
    }

    fn fields(&self) -> Vec<Field<'_>> {
        vec![Field::new(TITLE, 1)]
    }
}

/// Returns the messages of the kind `kind` that finishing `result` delivers.
fn finished(kind: Message, dry_run: bool, result: Result<Listing<Planet>, Lost>) -> String {
    let mut recorded = Recorded::default();
    let mut run = parse_against(Cli::command(), &[]);
    run.dry_mode = dry_run;
    let (spelling, document) = run.named(PLANET_LISTING);
    respond(&mut recorded, &mut run, spelling, document, result);
    of_kind(&recorded, kind)
}

/// Returns the text of the messages in `recorded` of the kind `kind`.
fn of_kind(recorded: &Recorded, kind: Message) -> String {
    let texts = recorded.texts().into_iter();
    texts
        .filter(|(role, _)| *role == Role::Message(kind))
        .map(|(_, text)| text)
        .collect()
}

/// Returns what standard error gets when the tool refuses `words`.
fn refused(words: &[&str]) -> String {
    let mut err = Vec::new();
    let args = std::iter::once("tool").chain(words.iter().copied());
    let parsed = crate::parse_to::<Cli>(&mut Sink::new(Vec::new(), &mut err), &Tool::new(), args);
    assert!(parsed.is_err());
    String::from_utf8(err).unwrap()
}

/// Returns a listing with [`TITLE`] in its description, its notes and its
/// step.
fn listing() -> Listing<Planet> {
    Listing::new(Vec::new(), 0)
        .described(TITLE)
        .note(TITLE)
        .step(crate::Step::new(TITLE))
}

/// Returns a message of the kind `kind` with [`TITLE`] as its value, and
/// whether the kind prints a value.
fn printed(kind: Message) -> (String, bool) {
    match kind {
        Message::Refusal => (refused(&["list", TITLE]), true),
        // The group's page holds the tool's own help and no value.
        Message::RefusalHelp => (refused(&[]), false),
        Message::Failure => (finished(kind, false, Err(Lost)), true),
        Message::Note => (finished(kind, false, Ok(listing())), true),
        // A release build prints no warning.
        Message::DebugWarning => (finished(kind, false, Err(Lost)), cfg!(debug_assertions)),
        Message::DryRun => (finished(kind, true, Ok(listing())), false),
        Message::Prompt => {
            let mut err = Vec::new();
            let mut sink = Sink::with_input(Vec::new(), &mut err, &b"y\n"[..], true);
            let yes = Yes::default();
            let mut run = parse_against(Cli::command(), &[]);
            run.confirm_to(&mut sink, yes, TITLE).unwrap();
            let mut text = String::from_utf8(err).unwrap();
            text.push('\n');
            (text, true)
        }
        Message::Echo => {
            let mut recorded = Recorded::default();
            echo(&mut recorded, &Cli::command(), &[TITLE.into()]);
            (of_kind(&recorded, kind), false)
        }
        Message::FailedWrite => {
            let mut recorded = Recorded::default();
            recorded.report_failed_write(&io::Error::other(TITLE));
            (of_kind(&recorded, kind), true)
        }
    }
}

#[test]
fn every_kind_of_message_prints_the_characters_of_a_value_as_a_table_cell_does() {
    for kind in KINDS {
        let (text, holds_value) = printed(kind);

        for line in text.split_terminator('\n') {
            assert!(!line.chars().any(is_escaped), "{kind:?}: {line:?}");
            assert!(!line.starts_with("by"), "{kind:?}: {line:?}");
        }
        assert_eq!(text.contains(SEPARATOR), holds_value, "{kind:?}: {text}");
    }
}
