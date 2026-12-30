//! The styles of a failure and of a table's cells on the standard streams,
//! which each test reads from a copy of this test binary that prints with
//! `CLICOLOR_FORCE` set. That variable styles a pipe as a terminal is
//! styled, so the tests need no terminal (ADR-0133, ADR-0316). shelf's
//! `tests/terminal.rs` covers the terminals themselves.

#![expect(
    clippy::unwrap_used,
    reason = "a test fails by the panic of the step that went wrong"
)]
#![cfg_attr(test, allow(clippy::disallowed_methods, reason = "BASE-5: test code"))]

use std::process::Command;

use crumbkit::{Document, DryRun, Error, Failure, Row, Run, Sink, Stream, Style, Tool, ViewFlags};
use schemars::JsonSchema;
use serde::Serialize;

/// Tells a test that runs as the child to print.
const CHILD: &str = "CRUMBKIT_STANDARD_STYLES_CHILD";

/// The styled `error:` label of a failure.
const LABEL: &str = "\u{1b}[1m\u{1b}[31merror:\u{1b}[0m";

/// A tool record that follows the terminal and the colour variables.
const TOOL: Tool = Tool::new();

/// A tool record that turns terminal detection off.
const UNDETECTED: Tool = Tool::new().output(
    crumbkit::tool::Output::new().without_terminal_detection("The tests run at a terminal."),
);

/// A row whose position is bold.
#[derive(Serialize, JsonSchema)]
struct Entry {
    /// The entry's position.
    position: u32,
}

impl Row for Entry {
    const COLUMNS: &'static [&'static str] = &["position"];

    fn cell_style(&self, _column: &str) -> Option<Style> {
        Some(Style::Emphasis)
    }
}

const ENTRIES: Document<Vec<Entry>> = Document::new("tool", "entries", 1, "The test rows.");
const ENTRY_STREAM: Document<Stream<Entry>> =
    Document::new("tool", "entry-stream", 1, "The test rows.");

/// The failure that each child prints.
#[derive(Debug)]
struct Unreadable;

impl std::fmt::Display for Unreadable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the list cannot be read")
    }
}

impl std::error::Error for Unreadable {}

impl Failure for Unreadable {
    fn code(&self) -> crumbkit::Code<'_> {
        crumbkit::Code::from_spelling("tool::lists::unreadable")
    }

    fn recovery(&self) -> crumbkit::Recovery {
        crumbkit::Recovery::None {
            reason: "nothing repairs the test".into(),
        }
    }
}

/// Returns the failure as a handler returns it.
fn failure<T>() -> Result<T, Error> {
    Err(Unreadable.into())
}

/// Returns the run of `tool` that the child prints with.
fn run(tool: &Tool) -> Run {
    Run::new(
        ViewFlags::new(),
        DryRun::default(),
        clap::Command::new("tool"),
        tool,
        ["tool"],
    )
    .unwrap()
}

/// Runs the test `name` again as the child, which calls `print`, and returns
/// what the child wrote to standard output and to standard error. In the
/// child itself it calls `print` and returns `None`.
fn printed(name: &str, print: impl FnOnce()) -> Option<(String, String)> {
    if std::env::var_os(CHILD).is_some() {
        print();
        return None;
    }
    let mut child = Command::new(std::env::current_exe().unwrap());
    child
        .args(["--exact", name, "--nocapture", "--test-threads", "1"])
        .env(CHILD, "1")
        .env("CLICOLOR_FORCE", "1")
        .env_remove("NO_COLOR");
    let output = child.output().unwrap();
    let text = |bytes| String::from_utf8(bytes).unwrap();
    Some((text(output.stdout), text(output.stderr)))
}

/// Runs the test `name` as [`printed`] does with a `print` that prints the
/// failure, and returns what the child wrote to standard error.
fn printed_failure(name: &str, print: impl FnOnce()) -> Option<String> {
    let (_, err) = printed(name, print)?;
    assert!(err.contains("the list cannot be read"), "{err:?}");
    Some(err)
}

#[test]
fn finish_styles_a_failure() {
    let name = "finish_styles_a_failure";
    let text = printed_failure(name, || {
        let _ = crumbkit::finish(run(&TOOL), ENTRIES, failure());
    });

    assert!(
        text.as_ref().is_none_or(|text| text.contains(LABEL)),
        "{text:?}"
    );
}

#[test]
fn stream_styles_the_failure_that_ends_it() {
    let name = "stream_styles_the_failure_that_ends_it";
    let text = printed_failure(name, || {
        let streaming = crumbkit::stream(run(&TOOL), ENTRY_STREAM).unwrap();
        let _ = streaming.end(failure());
    });

    assert!(
        text.as_ref().is_none_or(|text| text.contains(LABEL)),
        "{text:?}"
    );
}

#[test]
fn stream_to_styles_the_failure_that_ends_it_on_a_standard_sink() {
    let name = "stream_to_styles_the_failure_that_ends_it_on_a_standard_sink";
    let text = printed_failure(name, || {
        let mut sink = Sink::standard();
        let streaming = crumbkit::stream_to(&mut sink, run(&TOOL), ENTRY_STREAM).unwrap();
        let _ = streaming.end(failure());
    });

    assert!(
        text.as_ref().is_none_or(|text| text.contains(LABEL)),
        "{text:?}"
    );
}

#[test]
fn a_tool_that_turns_terminal_detection_off_prints_a_plain_failure() {
    let name = "a_tool_that_turns_terminal_detection_off_prints_a_plain_failure";
    let text = printed_failure(name, || {
        let _ = crumbkit::finish(run(&UNDETECTED), ENTRIES, failure());
    });

    assert!(
        text.as_ref().is_none_or(|text| !text.contains('\u{1b}')),
        "{text:?}"
    );
}

#[test]
fn finish_styles_a_table_s_cells() {
    let name = "finish_styles_a_table_s_cells";
    let text = printed(name, || {
        let entries: Result<_, Error> = Ok(vec![Entry { position: 7 }]);
        let _ = crumbkit::finish(run(&TOOL), ENTRIES, entries);
    });

    assert!(
        text.as_ref()
            .is_none_or(|(out, _)| out.contains("POSITION\n\u{1b}[1m7\u{1b}[0m\n")),
        "{text:?}"
    );
}
