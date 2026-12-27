//! Tests of `self usage`'s paging: its text prints at most 20 findings and
//! the count line by default, `--json` prints the first 25 with the total,
//! and `--all` prints every finding.

use std::io::Cursor;

use clap::{Args as _, Command, FromArgMatches as _};
use crumbkit::{DryRun, Run, Sink, Tool, ViewFlags, finish_to};
use jiff::Span;
use serde_json::{Value, json};

use super::super::{SELF_USAGE, SelfUsage, report_page};
use crate::testing::{line, now, selection};

/// The commands of [`tool`] that the log names, each of which the log
/// repeats once, so `self usage` has one finding for each.
const COMMANDS: usize = 30;

/// Returns the name of the `index`th command of [`tool`], such as `c07`.
fn name(index: usize) -> String {
    format!("c{index:02}")
}

/// Returns a built tool named shelf with `self usage` and [`COMMANDS`]
/// commands.
fn tool() -> Command {
    let usage = SelfUsage::augment_args(Command::new("usage"));
    let mut tool = Command::new("shelf").subcommand(Command::new("self").subcommand(usage));
    for index in 0..COMMANDS {
        tool = tool.subcommand(Command::new(name(index)));
    }
    tool.build();
    tool
}

/// Returns a log in which a person runs each command of [`tool`] twice
/// with the same arguments 5 seconds apart, an identical repeat.
fn log() -> String {
    (0..COMMANDS)
        .flat_map(|index| {
            let secs = 3_000 - 10 * u64::try_from(index).unwrap();
            let args = json!({"args": format!("{index:016x}")});
            [
                line(secs, &name(index), &args),
                line(secs - 5, &name(index), &args),
            ]
        })
        .collect()
}

/// Returns the output of `shelf self usage` followed by `words`, with
/// `--json` when `json` is true, as the tool's handler prints it.
fn printed(words: &[&str], json: bool) -> (String, String) {
    let typed: Vec<&str> = ["shelf", "self", "usage"]
        .iter()
        .chain(words)
        .copied()
        .collect();
    let mut command = tool();
    let matches = command.try_get_matches_from_mut(&typed).unwrap();
    let (_, matches) = matches.subcommand().unwrap();
    let (_, matches) = matches.subcommand().unwrap();
    let args = SelfUsage::from_arg_matches(matches).unwrap();
    let listing = report_page(
        &command,
        &Tool::new(),
        Some(Cursor::new(log())),
        &selection(Span::new().days(1), now()),
        args.page.limit(),
    );
    let run = Run::new(
        ViewFlags::new().json(json),
        DryRun::default(),
        tool(),
        &Tool::new(),
        typed,
    )
    .unwrap();
    let mut out = Vec::new();
    let mut err = Vec::new();
    finish_to(
        &mut Sink::new(&mut out, &mut err),
        run,
        SELF_USAGE,
        Ok::<_, crumbkit::Error>(listing),
    );
    (
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

#[test]
fn the_text_prints_20_findings_and_the_count_line_names_the_command_that_prints_every_one() {
    let (out, err) = printed(&[], false);

    let rows = out
        .lines()
        .filter(|row| row.starts_with("identical repeat"))
        .count();
    assert_eq!(rows, 20, "{out}");
    assert_eq!(
        err.lines().next(),
        Some("20 of 30 findings; `shelf self usage --all` prints every one"),
        "{err}"
    );
}

#[test]
fn json_without_limit_prints_the_first_25_findings_and_says_rows_were_left_out() {
    let (out, _) = printed(&[], true);

    let document: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(document["data"].as_array().unwrap().len(), 25, "{out}");
    assert_eq!(document["total"], COMMANDS, "{out}");
    assert_eq!(document["truncated"], true, "{out}");
}

#[test]
fn json_with_all_prints_every_finding() {
    let (out, _) = printed(&["--all"], true);

    let document: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(
        document["data"].as_array().unwrap().len(),
        COMMANDS,
        "{out}"
    );
    assert_eq!(document["truncated"], false, "{out}");
}

#[test]
fn limit_and_all_choose_how_many_findings_the_text_prints() {
    let (limited, err) = printed(&["--limit", "3"], false);
    let (all, _) = printed(&["--all"], false);

    let rows = |out: &str| {
        out.lines()
            .filter(|row| row.starts_with("identical repeat"))
            .count()
    };
    assert_eq!(rows(&limited), 3, "{limited}");
    assert!(
        err.starts_with("3 of 30 findings; `shelf self usage --all` prints every one"),
        "{err}"
    );
    assert_eq!(rows(&all), COMMANDS, "{all}");
}
