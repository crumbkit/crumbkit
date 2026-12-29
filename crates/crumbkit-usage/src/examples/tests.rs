use clap::{Args, Command};
use crumbkit::ViewFlags;
use crumbkit::help::Example;

use super::{
    SELF_FIGURES_LIST_EXAMPLES, SELF_RUNS_EXPORT_EXAMPLES, SELF_RUNS_LIST_EXAMPLES,
    SELF_USAGE_EXAMPLES,
};
use crate::{SelfFigures, SelfRuns, SelfRunsExport, SelfUsage};

/// Returns the words and the description of each example in `examples`.
fn texts(examples: &[Example]) -> Vec<(&'static [&'static str], &'static str)> {
    examples
        .iter()
        .map(|example| (example.words(), example.about()))
        .collect()
}

/// Parses each example's words as the arguments of a command whose
/// arguments are `T`, beside the view flags that every crumbkit tool takes,
/// such as `--json`, and returns the words that the command refused.
fn refused<T: Args>(examples: &[Example]) -> Vec<String> {
    let command = ViewFlags::augment_args(T::augment_args(Command::new("tool")));
    examples
        .iter()
        .filter(|example| {
            let line = std::iter::once("tool").chain(example.words().iter().copied());
            command.clone().try_get_matches_from(line).is_err()
        })
        .map(|example| example.words().join(" "))
        .collect()
}

#[test]
fn the_four_example_lists_hold_the_seven_texts_that_tools_copied() {
    let since: &[&str] = &["--since", "1d"];
    let since_all: &[&str] = &["--since", "1d", "--all"];
    let json: &[&str] = &["--json"];
    let after: &[&str] = &["--json", "--after", "00f067aa0ba902b7"];

    assert_eq!(
        texts(SELF_USAGE_EXAMPLES),
        [
            (&[][..], "Report the findings of the last 7 days"),
            (since, "Report the findings of the last day"),
        ]
    );
    assert_eq!(
        texts(SELF_FIGURES_LIST_EXAMPLES),
        [(
            &[][..],
            "Print the figures of each command over the last 7 days"
        )]
    );
    assert_eq!(
        texts(SELF_RUNS_LIST_EXAMPLES),
        [
            (
                &[][..],
                "Print each run of the last 7 days, grouped by session"
            ),
            (since_all, "Print every run of the last day"),
        ]
    );
    assert_eq!(
        texts(SELF_RUNS_EXPORT_EXAMPLES),
        [
            (json, "Print every line of the usage log as JSON"),
            (
                after,
                "Print the records after the last run that an earlier export printed"
            ),
        ]
    );
}

#[test]
fn every_example_parses_as_a_command_line_of_its_own_command() {
    assert_eq!(
        refused::<SelfUsage>(SELF_USAGE_EXAMPLES),
        Vec::<String>::new()
    );
    assert_eq!(
        refused::<SelfFigures>(SELF_FIGURES_LIST_EXAMPLES),
        Vec::<String>::new()
    );
    assert_eq!(
        refused::<SelfRuns>(SELF_RUNS_LIST_EXAMPLES),
        Vec::<String>::new()
    );
    assert_eq!(
        refused::<SelfRunsExport>(SELF_RUNS_EXPORT_EXAMPLES),
        Vec::<String>::new()
    );
}

#[test]
fn no_example_repeats_its_command_s_path_in_its_words() {
    let path_words = ["self", "usage", "figures", "runs", "list", "export"];
    let lists = [
        SELF_USAGE_EXAMPLES,
        SELF_FIGURES_LIST_EXAMPLES,
        SELF_RUNS_LIST_EXAMPLES,
        SELF_RUNS_EXPORT_EXAMPLES,
    ];

    for example in lists.iter().flat_map(|list| list.iter()) {
        let words = example.words();
        assert!(
            !words.iter().any(|word| path_words.contains(word)),
            "{words:?} repeats a word of the command's path, which help prints before the words"
        );
    }
}
