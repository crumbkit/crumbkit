//! Tests for the count line, which ends the rows of a listing whose text
//! leaves rows out, and for the 20 rows that the default text prints when
//! the caller typed neither `--limit` nor `--all`.

use clap::{Arg, CommandFactory as _};

use super::{
    Cli, PLANET_LISTING, Planet, SHOW_STEP_LINES, finish_output, finish_with, mercury,
    parse_against, saturn, show_step,
};
use crate::Listing;

/// Returns `count` planets, alternating Mercury and Saturn.
fn planets(count: usize) -> Vec<Planet> {
    (0..count)
        .map(|n| if n % 2 == 0 { mercury() } else { saturn() })
        .collect()
}

/// Returns the number of rows that `out` prints below its header.
fn rows_below_header(out: &str) -> usize {
    out.lines().count().saturating_sub(1)
}

#[test]
fn the_count_line_gives_the_shown_rows_the_total_and_the_command_that_prints_every_one() {
    let listing = Listing::new(planets(2), 8).described("planets");

    let finished = finish_with(&[], PLANET_LISTING, listing);

    assert_eq!(
        finished.err,
        "2 of 8 planets; `tool list --all` prints every one\n"
    );
}

#[test]
fn the_count_line_of_a_listing_without_a_description_gives_the_numbers_alone() {
    let finished = finish_with(&[], PLANET_LISTING, Listing::new(planets(2), 8));

    assert_eq!(finished.err, "2 of 8; `tool list --all` prints every one\n");
}

#[test]
fn the_count_line_puts_all_in_place_of_the_limit_that_the_caller_typed() {
    let listing = || Listing::new(planets(2), 8).described("planets");

    let spaced = finish_with(&["--limit", "2"], PLANET_LISTING, listing());
    let joined = finish_with(&["--limit=2"], PLANET_LISTING, listing());

    let expected = "2 of 8 planets; `tool list --all` prints every one\n";
    assert_eq!(spaced.err, expected);
    assert_eq!(joined.err, expected);
}

#[test]
fn the_count_line_keeps_the_other_words_that_the_caller_typed() {
    let listing = Listing::new(planets(2), 8).described("planets");

    let finished = finish_with(&["--limit", "2", "--long"], PLANET_LISTING, listing);

    assert_eq!(
        finished.err,
        "2 of 8 planets; `tool list --all --long` prints every one\n"
    );
}

#[test]
fn the_count_line_withholds_a_typed_value_that_a_message_would_not_quote() {
    let command =
        Cli::command().mut_subcommand("list", |list| list.arg(Arg::new("owner").long("owner")));
    let output = parse_against(command, &["--owner", "doe@example.org"]);
    let listing = Listing::new(planets(2), 8).described("planets");

    let finished = finish_output(output, PLANET_LISTING, listing);

    assert!(
        !finished.err.contains("doe@example.org"),
        "{}",
        finished.err
    );
    assert_eq!(
        finished.err,
        "2 of 8 planets; `tool list --owner (not quoted) --all` prints every one\n"
    );
}

#[test]
fn the_count_line_of_a_listing_without_a_total_says_more_rows_match() {
    let listing = Listing::uncounted(planets(2), true).described("planets");

    let finished = finish_with(&[], PLANET_LISTING, listing);

    assert_eq!(
        finished.err,
        "2 planets, and more match; `tool list --all` prints every one\n"
    );
}

#[test]
fn the_count_line_of_a_listing_without_a_total_names_one_row_with_its_singular() {
    let listing = Listing::uncounted(planets(1), true)
        .described("planets")
        .singular("planet");

    let finished = finish_with(&[], PLANET_LISTING, listing);

    assert_eq!(
        finished.err,
        "1 planet, and more match; `tool list --all` prints every one\n"
    );
}

#[test]
fn the_count_line_of_a_capped_listing_gives_the_lower_bound_and_the_rows_that_all_prints() {
    let listing = Listing::new(planets(2), 100)
        .capped(true)
        .described("records");

    let finished = finish_with(&[], PLANET_LISTING, listing);

    assert_eq!(
        finished.err,
        "2 of at least 100 records; `tool list --all` prints 100 of them\n"
    );
}

#[test]
fn the_count_line_of_a_capped_listing_that_shows_every_row_it_read_names_no_command() {
    let listing = Listing::new(planets(3), 3)
        .capped(true)
        .described("records");

    let finished = finish_with(&["--all"], PLANET_LISTING, listing);

    assert_eq!(finished.err, "3 records, and more match\n");
}

#[test]
fn the_count_line_no_longer_names_the_bound_of_limit() {
    let listing = Listing::new(planets(2), 8)
        .described("planets")
        .bounded(100);

    let finished = finish_with(&[], PLANET_LISTING, listing);

    assert_eq!(
        finished.err,
        "2 of 8 planets; `tool list --all` prints every one\n"
    );
}

#[test]
fn the_count_line_comes_directly_after_the_rows_and_before_the_next_step() {
    let listing = Listing::new(planets(2), 8)
        .described("planets")
        .step(show_step());

    let finished = finish_with(&[], PLANET_LISTING, listing);

    assert_eq!(
        finished.err,
        format!("2 of 8 planets; `tool list --all` prints every one\n{SHOW_STEP_LINES}")
    );
}

#[test]
fn text_without_limit_or_all_prints_at_most_20_rows_and_counts_the_rest() {
    let listing = Listing::new(planets(25), 30).described("planets");

    let finished = finish_with(&[], PLANET_LISTING, listing);

    assert_eq!(rows_below_header(&finished.out), 20);
    assert_eq!(
        finished.err,
        "20 of 30 planets; `tool list --all` prints every one\n"
    );
}

#[test]
fn text_of_a_listing_that_holds_every_row_still_stops_at_20_and_says_so() {
    let listing = Listing::new(planets(22), 22).described("planets");

    let finished = finish_with(&[], PLANET_LISTING, listing);

    assert_eq!(rows_below_header(&finished.out), 20);
    assert_eq!(
        finished.err,
        "20 of 22 planets; `tool list --all` prints every one\n"
    );
}

#[test]
fn text_with_all_prints_every_row_with_no_count_line() {
    let listing = Listing::new(planets(22), 22).described("planets");

    let finished = finish_with(&["--all"], PLANET_LISTING, listing);

    assert_eq!(rows_below_header(&finished.out), 22);
    assert_eq!(finished.err, "");
}

#[test]
fn text_with_a_typed_limit_prints_that_many_rows() {
    let listing = Listing::new(planets(25), 30).described("planets");

    let finished = finish_with(&["--limit", "25"], PLANET_LISTING, listing);

    assert_eq!(rows_below_header(&finished.out), 25);
    assert_eq!(
        finished.err,
        "25 of 30 planets; `tool list --all` prints every one\n"
    );
}

#[test]
fn json_keeps_every_row_of_the_page_without_limit_or_all() {
    let listing = Listing::new(planets(25), 30).described("planets");

    let finished = finish_with(&["--json"], PLANET_LISTING, listing);

    let document: serde_json::Value = serde_json::from_str(&finished.out).unwrap();
    assert_eq!(document["data"].as_array().unwrap().len(), 25);
    assert_eq!(document["total"], 30);
    assert_eq!(document["truncated"], true);
    assert_eq!(finished.err, "");
}

#[test]
fn text_of_a_command_without_limit_and_all_prints_every_row_and_no_count_line() {
    use clap::Args as _;
    let command = crate::ViewFlags::augment_args(clap::Command::new("tool"))
        .subcommand(clap::Command::new("list"));
    let output = parse_against(command, &[]);

    let finished = finish_output(output, PLANET_LISTING, Listing::from_all(planets(30), None));

    assert_eq!(rows_below_header(&finished.out), 30);
    assert_eq!(finished.err, "");
}

#[test]
fn the_count_line_after_a_typed_all_names_no_command() {
    let listing = Listing::new(planets(2), 8).described("planets");

    let finished = finish_with(&["--all"], PLANET_LISTING, listing);

    assert_eq!(finished.err, "2 of 8 planets\n");
}
