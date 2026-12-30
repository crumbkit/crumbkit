//! Tests for the release trial's summary: the verdict line, the sections of
//! changed and unchanged screens, failed builds and the line diff.

use super::super::COMMANDS;
use super::{Screen, Side, Trial, diff};

/// Returns a screen that exits with 0 and prints `output`.
fn screen(output: &str) -> Screen {
    Screen {
        code: Some(0),
        output: output.to_owned(),
    }
}

/// Returns a side that built and printed `outputs`, one per command.
fn built(version: &str, outputs: [&str; 4]) -> Side {
    Side {
        version: version.to_owned(),
        screens: Ok(outputs.into_iter().map(screen).collect()),
    }
}

/// Returns a side whose build failed with `cargo`'s output.
fn failed(version: &str, cargo: &str) -> Side {
    Side {
        version: version.to_owned(),
        screens: Err(cargo.to_owned()),
    }
}

const SAME: [&str; 4] = ["usage\n", "a  one\nb  two\n", "s1\n", "report\n"];

#[test]
fn the_summary_names_each_changed_screen_and_shows_its_diff() {
    let trial = Trial {
        published: built("0.10.0", SAME),
        candidate: built(
            "0.10.1",
            ["usage\n", "a  one\nb  TWO\n", "s1\n", "report v2\n"],
        ),
        breaking: false,
    };
    let summary = trial.to_string();
    assert_eq!(
        trial.changed(),
        vec!["trew commands list".to_owned(), "trew report".to_owned()]
    );
    let first = summary.lines().nth(2).unwrap();
    assert!(
        first.contains("2 of 4 default screens differ: trew commands list, trew report"),
        "{summary}"
    );
    assert!(summary.contains("-b  two\n+b  TWO\n"), "{summary}");
    assert!(summary.contains("-report\n+report v2\n"), "{summary}");
    assert!(
        summary.contains("## `trew schemas list`\n\nThe same with both builds"),
        "{summary}"
    );
    assert!(trial.passes());
}

#[test]
fn a_changed_exit_code_alone_counts_as_a_changed_screen() {
    let mut candidate = built("0.10.1", SAME);
    if let Ok(screens) = &mut candidate.screens {
        screens[3].code = Some(1);
    }
    let trial = Trial {
        published: built("0.10.0", SAME),
        candidate,
        breaking: false,
    };
    assert_eq!(trial.changed(), vec!["trew report".to_owned()]);
    assert!(
        trial
            .to_string()
            .contains("exits with 0 with the published crumbkit and 1 with the candidate")
    );
}

#[test]
fn unchanged_screens_pass_and_say_so() {
    let trial = Trial {
        published: built("0.10.0", SAME),
        candidate: built("0.10.1", SAME),
        breaking: false,
    };
    assert!(trial.passes());
    assert_eq!(trial.changed(), Vec::<String>::new());
    assert!(
        trial
            .to_string()
            .contains("its default screens are the same")
    );
    assert_eq!(
        trial
            .to_string()
            .matches("The same with both builds")
            .count(),
        COMMANDS.len()
    );
}

#[test]
fn a_failed_candidate_build_fails_and_says_to_fix_main_when_the_release_is_not_breaking() {
    let trial = Trial {
        published: built("0.10.0", SAME),
        candidate: failed("0.10.1", "error[E0425]: cannot find value"),
        breaking: false,
    };
    assert!(!trial.passes());
    let summary = trial.to_string();
    assert!(
        summary.contains("Fix this on main before the release merges."),
        "{summary}"
    );
    assert!(
        summary.contains("error[E0425]: cannot find value"),
        "{summary}"
    );
}

#[test]
fn a_failed_candidate_build_of_a_breaking_release_says_first_that_it_is_expected() {
    let trial = Trial {
        published: built("0.10.0", SAME),
        candidate: failed("0.11.0", "error"),
        breaking: true,
    };
    assert!(!trial.passes());
    let first = trial.to_string().lines().nth(2).unwrap().to_owned();
    assert!(first.contains("so a failed build is expected"), "{first}");
}

#[test]
fn a_failed_published_build_makes_the_trial_void_and_passes() {
    let trial = Trial {
        published: failed("0.10.0", "error"),
        candidate: built("0.10.1", SAME),
        breaking: false,
    };
    assert!(trial.passes());
    assert!(
        trial
            .to_string()
            .contains("this trial is void and the release may merge")
    );
}

#[test]
fn a_trial_whose_two_builds_fail_is_void_and_passes() {
    let trial = Trial {
        published: failed("0.10.0", "error: published"),
        candidate: failed("0.10.1", "error: candidate"),
        breaking: false,
    };
    assert!(trial.passes());
    let summary = trial.to_string();
    let first = summary.lines().nth(2).unwrap();
    assert!(
        first.contains("this trial is void and the release may merge"),
        "{summary}"
    );
    assert!(summary.contains("error: published") && summary.contains("error: candidate"));
}

#[test]
fn the_summary_shows_the_output_of_an_unchanged_screen() {
    let trial = Trial {
        published: built("0.10.0", SAME),
        candidate: built("0.10.1", SAME),
        breaking: false,
    };
    assert!(trial.to_string().contains("```text\na  one\nb  two\n```"));
}

#[test]
fn output_holding_a_code_fence_cannot_close_the_summarys_fence() {
    let trial = Trial {
        published: built("0.10.0", SAME),
        candidate: built("0.10.1", ["usage\n```\n", SAME[1], SAME[2], SAME[3]]),
        breaking: false,
    };
    assert!(trial.to_string().contains("````diff\n"));
}

#[test]
fn the_diff_marks_removed_added_and_kept_lines_in_order() {
    assert_eq!(diff("a\nb\nc\n", "a\nc\nd\n"), " a\n-b\n c\n+d\n");
    assert_eq!(diff("", "x\n"), "+x\n");
    assert_eq!(diff("x\n", ""), "-x\n");
}
