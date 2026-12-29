//! Tests for how `finish_to` prints a listing: the total and `truncated`
//! in JSON, and the footer, the note and the `Next:` line on standard error in text.

use std::process::ExitCode;

use clap::{Arg, Command, CommandFactory as _, Parser};

use super::{
    Cli, PLANET_LISTING, Planet, SHOW_STEP_LINES, finish_output, finish_with, mercury,
    parse_against, saturn, show_step,
};
use crate::{Call, Listing, Page, Step, ViewFlags};

/// Returns a listing of Mercury and Saturn out of `total` planets.
fn two_of(total: usize) -> Listing<Planet> {
    Listing::new(vec![mercury(), saturn()], total)
}

/// Returns a listing of Mercury and Saturn out of `total` planets whose next
/// step is `tool show <NAME>...`.
fn two_of_with_next(total: usize) -> Listing<Planet> {
    two_of(total).step(show_step())
}

#[test]
fn a_listing_that_shows_fewer_rows_than_the_total_has_a_footer_on_standard_error() {
    let finished = finish_with(&[], PLANET_LISTING, two_of(8));

    let expected = "\
NAME     MOONS
Mercury  0
Saturn   274
";
    assert_eq!(finished.out, expected);
    assert_eq!(finished.err, "2 of 8; `tool list --all` prints every one\n");
}

#[test]
fn the_footer_names_the_rows_with_the_listings_description() {
    let finished = finish_with(&[], PLANET_LISTING, two_of(8).described("planets"));

    assert_eq!(
        finished.err,
        "2 of 8 planets; `tool list --all` prints every one\n"
    );
}

#[test]
fn a_listing_that_shows_every_row_has_no_footer() {
    let finished = finish_with(&[], PLANET_LISTING, two_of(2).described("planets"));

    assert_eq!(finished.out, "NAME     MOONS\nMercury  0\nSaturn   274\n");
    assert_eq!(finished.err, "");
}

#[test]
fn the_footer_of_a_listing_without_a_total_says_more_rows_match_without_a_count() {
    let listing = Listing::uncounted(vec![mercury(), saturn()], true).described("planets");

    let finished = finish_with(&[], PLANET_LISTING, listing);

    assert_eq!(
        finished.err,
        "2 planets, and more match; `tool list --all` prints every one\n"
    );
}

#[test]
fn the_footer_of_a_listing_without_a_total_or_a_description_names_rows() {
    let listing = Listing::uncounted(vec![mercury(), saturn()], true);

    let finished = finish_with(&[], PLANET_LISTING, listing);

    assert_eq!(
        finished.err,
        "2 rows, and more match; `tool list --all` prints every one\n"
    );
}

#[test]
fn the_footer_of_a_listing_without_a_total_names_one_row_with_the_listings_singular() {
    let listing = Listing::uncounted(vec![mercury()], true)
        .described("planets")
        .singular("planet");

    let finished = finish_with(&[], PLANET_LISTING, listing);

    assert_eq!(
        finished.err,
        "1 planet, and more match; `tool list --all` prints every one\n"
    );
}

#[test]
fn the_footer_of_a_listing_without_a_total_or_a_description_names_one_row_as_row() {
    let listing = Listing::uncounted(vec![mercury()], true);

    let finished = finish_with(&[], PLANET_LISTING, listing);

    assert_eq!(
        finished.err,
        "1 row, and more match; `tool list --all` prints every one\n"
    );
}

#[test]
fn the_footer_of_a_listing_with_a_total_keeps_the_plural_for_one_row() {
    let listing = Listing::new(vec![mercury()], 8)
        .described("planets")
        .singular("planet");

    let finished = finish_with(&[], PLANET_LISTING, listing);

    assert_eq!(
        finished.err,
        "1 of 8 planets; `tool list --all` prints every one\n"
    );
}

#[test]
fn the_footer_of_a_bounded_listing_without_a_total_names_the_bound() {
    let listing = Listing::uncounted(vec![mercury(), saturn()], true)
        .described("planets")
        .bounded(100);

    let finished = finish_with(&[], PLANET_LISTING, listing);

    assert_eq!(
        finished.err,
        "2 planets, and more match; `tool list --all` prints every one\n"
    );
}

#[test]
fn a_listings_json_without_a_total_has_truncated_and_no_total() {
    let listing = Listing::uncounted(vec![mercury(), saturn()], true);

    let finished = finish_with(&["--json"], PLANET_LISTING, listing);

    assert_eq!(
        finished.out,
        concat!(
            r#"{"schema":"solar/planet-listing/v1","data":[{"name":"Mercury","moons":0},{"name":"Saturn","moons":274}],"truncated":true}"#,
            "\n"
        )
    );
}

/// A command line that holds only the paging flags of a page of 2 rows.
#[derive(Parser)]
struct Paged {
    #[command(flatten)]
    page: Page<2>,
}

/// Returns the page of 2 rows that `flags` ask for.
fn page_of_two(flags: &[&str]) -> Page<2> {
    let args = std::iter::once("tool").chain(flags.iter().copied());
    Paged::try_parse_from(args).unwrap().page
}

/// Returns Mercury, Saturn and Mercury again, one row more than a page of 2.
fn three_planets() -> Vec<Planet> {
    vec![mercury(), saturn(), mercury()]
}

#[test]
fn the_json_of_an_uncounted_page_that_its_limit_cut_has_truncated_and_no_total() {
    let listing = page_of_two(&[]).uncounted(three_planets());

    let finished = finish_with(&["--json"], PLANET_LISTING, listing);

    assert_eq!(
        finished.out,
        concat!(
            r#"{"schema":"solar/planet-listing/v1","data":[{"name":"Mercury","moons":0},{"name":"Saturn","moons":274}],"truncated":true}"#,
            "\n"
        )
    );
}

#[test]
fn the_footer_of_an_uncounted_page_that_its_limit_cut_gives_no_count() {
    let listing = page_of_two(&[])
        .uncounted(three_planets())
        .described("planets");

    let finished = finish_with(&[], PLANET_LISTING, listing);

    assert_eq!(
        finished.err,
        "2 planets, and more match; `tool list --all` prints every one\n"
    );
}

#[test]
fn the_json_of_an_uncounted_page_that_holds_every_row_has_truncated_false_and_no_total() {
    let listing = page_of_two(&["--all"]).uncounted(three_planets());

    let finished = finish_with(&["--json"], PLANET_LISTING, listing);

    assert_eq!(
        finished.out,
        concat!(
            r#"{"schema":"solar/planet-listing/v1","data":[{"name":"Mercury","moons":0},{"name":"Saturn","moons":274},{"name":"Mercury","moons":0}],"truncated":false}"#,
            "\n"
        )
    );
}

#[test]
fn the_text_of_an_uncounted_page_that_holds_every_row_has_no_footer() {
    let listing = page_of_two(&["--all"])
        .uncounted(three_planets())
        .described("planets");

    let finished = finish_with(&[], PLANET_LISTING, listing);

    assert_eq!(finished.out.lines().count(), 4);
    assert_eq!(finished.err, "");
}

#[test]
fn the_count_line_note_and_next_line_differ_with_long_and_with_fields_only_in_the_typed_words() {
    let plain = finish_with(&[], PLANET_LISTING, two_of_with_note(8));
    let long = finish_with(&["--long"], PLANET_LISTING, two_of_with_note(8));
    let fields = finish_with(&["--fields", "au"], PLANET_LISTING, two_of_with_note(8));

    assert_eq!(
        long.out,
        "NAME     MOONS  RINGED\nMercury  0      false\nSaturn   274    true\n"
    );
    assert_eq!(fields.out, "AU\n0.39\n9.54\n");
    assert_eq!(
        long.err,
        plain
            .err
            .replace("`tool list --all`", "`tool list --long --all`")
    );
    assert_eq!(
        fields.err,
        plain
            .err
            .replace("`tool list --all`", "`tool list --fields au --all`")
    );
}

#[test]
fn a_listings_json_has_the_total_and_truncated_beside_the_data_and_no_description() {
    let finished = finish_with(&["--json"], PLANET_LISTING, two_of(8).described("planets"));

    assert_eq!(
        finished.out,
        concat!(
            r#"{"schema":"solar/planet-listing/v1","data":[{"name":"Mercury","moons":0},{"name":"Saturn","moons":274}],"total":8,"truncated":true}"#,
            "\n"
        )
    );
}

#[test]
fn a_listings_json_that_holds_every_row_has_the_total_and_truncated_false() {
    let finished = finish_with(&["--json"], PLANET_LISTING, Listing::new(Vec::new(), 0));

    assert_eq!(
        finished.out,
        concat!(
            r#"{"schema":"solar/planet-listing/v1","data":[],"total":0,"truncated":false}"#,
            "\n"
        )
    );
}

#[test]
fn a_listings_json_has_the_total_with_full() {
    let listing = Listing::new(vec![saturn()], 8);
    let finished = finish_with(&["--json", "--full"], PLANET_LISTING, listing);

    assert_eq!(
        finished.out,
        concat!(
            r#"{"schema":"solar/planet-listing/v1","data":[{"name":"Saturn","moons":274,"ringed":true,"au":9.54}],"total":8,"truncated":true}"#,
            "\n"
        )
    );
}

#[test]
fn a_listings_json_has_the_total_with_fields() {
    let listing = Listing::new(vec![saturn()], 8);
    let finished = finish_with(&["--json", "--fields", "au"], PLANET_LISTING, listing);

    assert_eq!(
        finished.out,
        concat!(
            r#"{"schema":"solar/planet-listing/v1","data":[{"au":9.54}],"total":8,"truncated":true}"#,
            "\n"
        )
    );
}

#[test]
fn the_next_line_follows_the_footer() {
    let finished = finish_with(&[], PLANET_LISTING, two_of_with_next(8));

    let expected = format!("2 of 8; `tool list --all` prints every one\n{SHOW_STEP_LINES}");
    assert_eq!(finished.code, ExitCode::SUCCESS);
    assert_eq!(finished.err, expected);
}

#[test]
fn the_next_line_is_the_only_note_when_there_is_no_footer() {
    let finished = finish_with(&[], PLANET_LISTING, two_of_with_next(2));

    assert_eq!(finished.err, SHOW_STEP_LINES);
}

/// Returns [`two_of_with_next`] with the note `Planets from the 2006
/// definition.`
fn two_of_with_note(total: usize) -> Listing<Planet> {
    two_of_with_next(total).note("Planets from the 2006 definition.")
}

#[test]
fn a_note_prints_after_the_footer_and_before_the_next_line() {
    let finished = finish_with(&[], PLANET_LISTING, two_of_with_note(8));

    let expected = format!(
        "2 of 8; `tool list --all` prints every one\nPlanets from the 2006 definition.\n{SHOW_STEP_LINES}"
    );
    assert_eq!(finished.err, expected);
}

#[test]
fn json_output_has_no_note() {
    let compact = finish_with(&["--json"], PLANET_LISTING, two_of_with_note(8));
    let full = finish_with(&["--json", "--full"], PLANET_LISTING, two_of_with_note(8));

    assert!(!compact.out.contains("2006"), "{}", compact.out);
    assert!(!full.out.contains("2006"), "{}", full.out);
}

#[test]
fn a_next_step_whose_call_does_not_resolve_is_left_out_and_the_exit_code_is_0() {
    let listing = || two_of(8).step(Step::new("Remove a planet.").call(Call::new(&["remove"])));

    let finished = finish_with(&[], PLANET_LISTING, listing());
    let json = finish_with(&["--json"], PLANET_LISTING, listing());

    assert_eq!(finished.code, ExitCode::SUCCESS);
    assert_eq!(finished.err, "2 of 8; `tool list --all` prints every one\n");
    assert!(!json.out.contains(r#""next""#), "{}", json.out);
}

#[test]
fn a_next_step_into_a_branch_the_run_did_not_parse_names_a_global_flag_of_the_root() {
    // The run parses `tool list`, so clap builds neither `moons` nor
    // `moons show`, and only a build of `moons` copies `--json` into `show`.
    let names = Arg::new("names")
        .required(true)
        .num_args(1..)
        .value_name("NAME");
    let moons = Command::new("moons").subcommand(Command::new("show").arg(names));
    let output = parse_against(Cli::command().subcommand(moons), &[]);
    let call = Call::new(&["moons", "show"])
        .arg("names")
        .arg(ViewFlags::JSON_ID);
    let listing = two_of(2).step(Step::new("Show moons as JSON.").call(call));

    let finished = finish_output(output, PLANET_LISTING, listing);

    assert_eq!(
        finished.err,
        "Next: Show moons as JSON.\n  tool moons show <NAME>... --json\n"
    );
}
