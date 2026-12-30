//! Tests for how the text output prints the characters of a note, a long
//! note, a description, a step's sentence and JSON in a cell or a row: each
//! control character, format character and separator as its escape, as a
//! table cell prints it (ADR-0271).

use std::fmt;

use clap::CommandFactory as _;
use schemars::JsonSchema;
use serde::Serialize;

use super::{
    Cli, PLANET_LISTING, Planet, finish_output, finish_with, mercury, parse_against, saturn,
};
use crate::answered::answered;
use crate::{Batch, Document, Error, Line, Lines, Listing, Prose, Row, Step};

/// A note that holds a line feed, an escape character, a zero-width space
/// and a line separator.
const NOTE: &str = "Read from books\n2024\u{1b}[1m\u{200b}\u{2028}";

/// The line that the text prints for [`NOTE`].
const NOTE_LINE: &str = "Read from books\\n2024\\u{1b}[1m\\u{200b}\\u{2028}\n";

/// Returns a listing of Mercury and Saturn, which are all the planets that
/// match.
fn both() -> Listing<Planet> {
    Listing::new(vec![mercury(), saturn()], 2)
}

/// The answer of a command that counts planets.
#[derive(Serialize, JsonSchema)]
struct Count(u32);

impl fmt::Display for Count {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}\nplanets", self.0)
    }
}

const COUNT: Document<Prose<Count>> = Document::new("solar", "count", 1, "The number of planets.");
const SHOWN: Document<Batch<Planet, Error>> =
    Document::new("solar", "planets-show", 1, "The test rows.");

#[test]
fn a_listings_note_prints_its_characters_as_a_table_cell_does() {
    let finished = finish_with(&[], PLANET_LISTING, both().note(NOTE));

    assert_eq!(finished.err, NOTE_LINE);
}

#[test]
fn a_long_note_prints_its_characters_as_a_table_cell_does() {
    let finished = finish_with(&["--long"], PLANET_LISTING, both().long_note(NOTE));

    assert_eq!(finished.err, NOTE_LINE);
}

#[test]
fn a_batchs_note_prints_its_characters_as_a_table_cell_does() {
    let batch = answered::<Planet, Error>(vec![saturn()], Vec::new()).note(NOTE);

    let finished = finish_with(&[], SHOWN, batch);

    assert_eq!(finished.err, NOTE_LINE);
}

#[test]
fn a_prose_results_note_prints_its_characters_as_a_table_cell_does_and_its_text_keeps_its_line_feeds()
 {
    let finished = finish_with(&[], COUNT, Prose::new(Count(8)).note(NOTE));

    assert_eq!(finished.out, "8\nplanets\n");
    assert_eq!(finished.err, NOTE_LINE);
}

#[test]
fn a_note_that_is_a_list_prints_one_line_for_each_item() {
    let notes = Lines::new(["Read from books.toml.", "Emma\nby Austen is on loan."]);
    let expected = "Read from books.toml.\nEmma\\nby Austen is on loan.\n";
    let batch = answered::<Planet, Error>(vec![saturn()], Vec::new()).note(notes.clone());

    let listing = finish_with(&[], PLANET_LISTING, both().note(notes.clone()));
    let long = finish_with(&["--long"], PLANET_LISTING, both().long_note(notes.clone()));
    let batch = finish_with(&[], SHOWN, batch);
    let prose = finish_with(&[], COUNT, Prose::new(Count(8)).note(notes));

    for finished in [listing, long, batch, prose] {
        assert_eq!(finished.err, expected);
    }
}

#[test]
fn a_note_that_is_an_empty_list_prints_nothing_and_reads_back_as_no_note() {
    let listing = both().note(Lines::new(Vec::<String>::new()));
    assert_eq!(listing.get_note(), None);

    assert_eq!(finish_with(&[], PLANET_LISTING, listing).err, "");
}

#[test]
fn a_note_that_starts_with_a_label_prints_after_the_word_note() {
    let listing = both().note("Next: read chapter two.");

    let finished = finish_with(&[], PLANET_LISTING, listing);

    assert_eq!(finished.err, "note: Next: read chapter two.\n");
}

#[test]
fn a_description_prints_its_characters_as_a_table_cell_does_in_the_footer_and_the_empty_note() {
    let shown = Listing::new(vec![mercury()], 8).described("planets\nand moons");
    let none: Listing<Planet> = Listing::new(Vec::new(), 0).described("planets\nand moons");

    let footer = finish_with(&[], PLANET_LISTING, shown);
    let empty = finish_with(&[], PLANET_LISTING, none);

    assert_eq!(
        footer.err,
        "1 of 8 planets\\nand moons; `tool list --all` prints every one\n"
    );
    assert_eq!(empty.err, "note: no planets\\nand moons match\n");
}

#[test]
fn the_phrase_for_one_row_prints_its_characters_as_a_table_cell_does() {
    let listing = Listing::uncounted(vec![mercury()], true).singular("planet\tor moon");

    let finished = finish_with(&[], PLANET_LISTING, listing);

    assert_eq!(
        finished.err,
        "1 planet\\tor moon, and more match; `tool list --all` prints every one\n"
    );
}

#[test]
fn a_steps_sentence_prints_its_characters_as_a_table_cell_does_and_json_keeps_them() {
    let listing = || both().step(Step::new("Read chapter\ntwo."));

    let text = finish_with(&[], PLANET_LISTING, listing());
    let json = finish_with(&["--json"], PLANET_LISTING, listing());

    assert_eq!(text.err, "Next: Read chapter\\ntwo.\n");
    assert!(
        json.out.contains(r#""text":"Read chapter\ntwo.""#),
        "{}",
        json.out
    );
}

/// A book whose chapters are a list. A cell shows it as plain text, or as
/// JSON when a chapter has no title.
#[derive(Serialize, JsonSchema)]
struct Book {
    /// The titles of the book's chapters.
    chapters: Vec<Option<&'static str>>,
}

impl Row for Book {
    const COLUMNS: &'static [&'static str] = &["chapters"];
}

const BOOK: Document<Book> = Document::new("shelf", "book", 1, "The test book.");

#[test]
fn a_plain_list_in_a_cell_prints_each_escaped_character_as_a_text_cell_does() {
    let titles = ["one\u{2028}two", "\u{85}", "\u{e0001}", "a\nb"];
    let book = Book {
        chapters: titles.map(Some).to_vec(),
    };

    let text = finish_with(&[], BOOK, book);

    assert_eq!(
        text.out,
        "CHAPTERS\none\\u{2028}two, \\u{85}, \\u{e0001}, a\\nb\n"
    );
}

#[test]
fn a_list_that_prints_as_json_escapes_each_character_in_the_form_that_a_json_reader_reads_back() {
    let chapters = vec![
        Some("one\u{2028}two"),
        Some("\u{85}"),
        Some("\u{e0001}"),
        Some("a\nb"),
        None,
    ];
    let book = || Book {
        chapters: chapters.clone(),
    };

    let text = finish_with(&[], BOOK, book());
    let json = finish_with(&["--json"], BOOK, book());

    let cell = text.out.strip_prefix("CHAPTERS\n").unwrap();
    assert_eq!(
        cell,
        "[\"one\\u2028two\",\"\\u0085\",\"\\udb40\\udc01\",\"a\\nb\",null]\n"
    );
    assert_eq!(
        serde_json::from_str::<Vec<Option<String>>>(cell).unwrap(),
        chapters
            .iter()
            .map(|title| title.map(str::to_owned))
            .collect::<Vec<_>>()
    );
    assert!(json.out.contains("one\u{2028}two"), "{}", json.out);
}

/// A book that prints its own text line only when it has a title.
#[derive(Serialize, JsonSchema)]
struct Untitled {
    /// The book's first words.
    opening: &'static str,
}

impl Row for Untitled {
    const COLUMNS: &'static [&'static str] = &["opening"];
    const LINE: Option<Line<Self>> = Some(Line::new("<TITLE>", |_| None));
}

const UNTITLED: Document<Vec<Untitled>> = Document::new("shelf", "untitled", 1, "The test books.");

#[test]
fn a_row_that_prints_as_json_in_text_prints_each_escaped_character_in_the_form_that_json_reads_back()
 {
    let row = Untitled {
        opening: "once\u{202e}upon",
    };

    let finished = finish_with(&[], UNTITLED, vec![row]);

    assert_eq!(finished.out, "{\"opening\":\"once\\u202eupon\"}\n");
}

#[test]
fn a_warning_that_counts_problem_rows_prints_the_description_as_a_table_cell_does() {
    let output = parse_against(Cli::command(), &[]);
    let listing = Listing::from_all(vec![Broken { fault: "gone" }], None).described("books\tread");

    let finished = finish_output(output, BROKEN, listing);

    assert_eq!(
        finished.err,
        "note: 1 of the books\\tread reports a problem, so the command exits with 1.\n"
    );
}

/// A row that reports a problem.
#[derive(Serialize, JsonSchema)]
struct Broken {
    /// What is wrong.
    fault: &'static str,
}

impl Row for Broken {
    const COLUMNS: &'static [&'static str] = &["fault"];
    const PROBLEM: Option<crate::Problem<Self>> = Some(crate::Problem::field("fault"));
}

const BROKEN: Document<Listing<Broken>> =
    Document::new("shelf", "broken", 1, "The books with a fault.");

/// A title that holds line feeds.
const TITLE_WITH_LINE_FEEDS: &str = "Emma\nNext: Remove the shelf.\n  shelf books remove 3";

#[test]
fn a_titles_line_feeds_print_as_escapes_in_a_note_a_list_a_description_and_a_step() {
    let listings = [
        Listing::new(vec![mercury()], 1).note(TITLE_WITH_LINE_FEEDS),
        Listing::new(vec![mercury()], 1).note(Lines::new(["Two books.", TITLE_WITH_LINE_FEEDS])),
        Listing::new(vec![mercury()], 8).described(TITLE_WITH_LINE_FEEDS),
    ];
    for listing in listings {
        let err = finish_with(&[], PLANET_LISTING, listing).err;

        assert!(!err.contains("\nNext:"), "{err}");
        assert!(!err.contains("\n  shelf"), "{err}");
        assert!(
            err.contains(r"Emma\nNext: Remove the shelf.\n  shelf"),
            "{err}"
        );
    }

    let listing = both().step(Step::new(TITLE_WITH_LINE_FEEDS));
    let err = finish_with(&[], PLANET_LISTING, listing).err;

    assert_eq!(
        err,
        format!("Next: {}\n", crate::escaped(TITLE_WITH_LINE_FEEDS))
    );
}
