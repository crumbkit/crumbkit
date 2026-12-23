//! The signal tests on Unix, where a test raises SIGTERM or SIGINT, and a
//! child that crumbkit hands the terminal to runs through `sh`.

use std::os::unix::process::ExitStatusExt as _;
use std::process::ExitCode;
use std::time::Duration;

use clap::Command;

use super::typed;
use super::{CHILD, is_child, log_lines, run_child, run_child_with};
use crate::recorder::start;
use crate::testing::TempDir;
use crumbkit::{Spelling, ToolName};

#[test]
fn a_signal_writes_an_interrupted_line_and_then_ends_the_process_as_the_signal_does() {
    let state = TempDir::new("signal");

    let status = run_child(
        "recorder::tests::processes::unix::the_signal_test_s_child_starts_the_log_and_raises_sigterm",
        &state,
    );

    assert_eq!(status.signal(), Some(signal_hook::consts::SIGTERM));
    let lines = log_lines(&state, "signalled");
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0]["tool"], "signalled");
    assert_eq!(lines[0]["interrupted"], true);
}

/// Runs only as the child of the signal test, which sets [`CHILD`]. It
/// starts the log, gives it the tool's name as `parse` does, and raises
/// SIGTERM, which the log's thread answers.
#[test]
fn the_signal_test_s_child_starts_the_log_and_raises_sigterm() {
    if !is_child() {
        return;
    }
    let _log = start();
    typed(
        &Command::new("signalled"),
        &["signalled".into()],
        Spelling::COLONS,
    );
    signal_hook::low_level::raise(signal_hook::consts::SIGTERM).unwrap();
    // The signal ends the process, so the test never gets past the wait.
    std::thread::sleep(Duration::from_secs(10));
    panic!("SIGTERM did not end the process");
}

#[test]
fn a_refused_program_variable_warns_once_when_parse_names_the_tool_and_never_on_the_signal_path() {
    let state = TempDir::new("signal-program");

    let output = run_child_with(
        "recorder::tests::processes::unix::the_program_warning_test_s_child_reaches_parse_and_raises_sigterm",
        &state,
        &[("SIGNALLED_PROGRAM", "Not A Name")],
    );

    assert_eq!(output.status.signal(), Some(signal_hook::consts::SIGTERM));
    let stderr = String::from_utf8(output.stderr).unwrap();
    let warning = stderr
        .find("warning: SIGNALLED_PROGRAM was ignored")
        .unwrap();
    let marker = stderr.find("CHILD-REACHED-PARSE").unwrap();
    assert!(warning < marker, "{stderr}");
    assert_eq!(stderr.matches("warning: SIGNALLED_PROGRAM").count(), 1);
    let lines = log_lines(&state, "signalled");
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0]["interrupted"], true);
    assert_eq!(lines[0].get("program"), None);
}

/// Runs only as the child of the program warning test. It starts the log,
/// gives it the tool's name as `parse` does, which reads the program
/// variable, prints a marker on standard error and raises SIGTERM.
#[test]
fn the_program_warning_test_s_child_reaches_parse_and_raises_sigterm() {
    if !is_child() {
        return;
    }
    let _log = start();
    typed(
        &Command::new("signalled"),
        &["signalled".into()],
        Spelling::COLONS.for_tool(ToolName::new("signalled")),
    );
    eprintln!("CHILD-REACHED-PARSE");
    signal_hook::low_level::raise(signal_hook::consts::SIGTERM).unwrap();
    // The signal ends the process, so the test never gets past the wait.
    std::thread::sleep(Duration::from_secs(10));
    panic!("SIGTERM did not end the process");
}

#[test]
fn ctrl_c_while_a_child_holds_the_terminal_ends_only_the_child_and_the_line_records_it() {
    let state = TempDir::new("hand-over");

    let status = run_child(
        "recorder::tests::processes::unix::the_hand_over_test_s_child_hands_the_terminal_to_a_child_that_ctrl_c_ends",
        &state,
    );

    assert_eq!(status.code(), Some(130), "the tool ended with {status:?}");
    let lines = log_lines(&state, "editing");
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0]["interrupted"], true);
    assert_eq!(lines[0]["exit"], 130);
}

/// Runs only as the child of the hand-over test, which sets [`CHILD`]. It
/// starts the log, which listens for SIGINT, and hands the terminal to a
/// shell that sends SIGINT to its process group, as Ctrl-C does, and ends
/// by it.
#[test]
fn the_hand_over_test_s_child_hands_the_terminal_to_a_child_that_ctrl_c_ends() {
    if !is_child() {
        return;
    }
    let _log = start();
    typed(
        &Command::new("editing"),
        &["editing".into()],
        Spelling::COLONS,
    );
    #[expect(
        clippy::disallowed_methods,
        reason = "the test builds the command that crumbkit hands the terminal to"
    )]
    let mut shell = std::process::Command::new("sh");
    shell.args(["-c", "kill -INT 0; sleep 5"]);
    let code = crumbkit_child::hand_over(super::bare_output(), shell);
    let number = if code == ExitCode::from(130) { 130 } else { 1 };
    #[expect(
        clippy::disallowed_methods,
        reason = "the child of the hand-over test reports the tool's exit code through its own"
    )]
    std::process::exit(number);
}

#[test]
fn a_sigint_that_arrives_after_a_child_has_held_the_terminal_leaves_the_tool_running() {
    let state = TempDir::new("late-hand-over");

    let status = run_child(
        "recorder::tests::processes::unix::the_late_hand_over_test_s_child_raises_sigint_after_its_child_exits",
        &state,
    );

    assert_eq!(status.code(), Some(0), "the tool ended with {status:?}");
    let lines = log_lines(&state, "late");
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0]["exit"], 0);
}

/// Runs only as the child of the late hand-over test, which sets [`CHILD`].
/// It starts the log, which listens for SIGINT, hands the terminal to a
/// shell that exits at once, which writes the line, then raises SIGINT, as
/// a Ctrl-C sent while the child ran can arrive after the child exits, and
/// ends with exit 0 if it is still running.
#[test]
fn the_late_hand_over_test_s_child_raises_sigint_after_its_child_exits() {
    if !is_child() {
        return;
    }
    let _log = start();
    typed(&Command::new("late"), &["late".into()], Spelling::COLONS);
    #[expect(
        clippy::disallowed_methods,
        reason = "the test builds the command that crumbkit hands the terminal to"
    )]
    let mut shell = std::process::Command::new("sh");
    shell.args(["-c", "exit 0"]);
    let _ = crumbkit_child::hand_over(super::bare_output(), shell);
    signal_hook::low_level::raise(signal_hook::consts::SIGINT).unwrap();
    std::thread::sleep(Duration::from_millis(200));
    #[expect(
        clippy::disallowed_methods,
        reason = "the child of the late hand-over test shows that it outlived SIGINT through its exit code"
    )]
    std::process::exit(0);
}

#[test]
fn a_signal_ends_the_process_when_the_extension_panics_while_the_line_is_written() {
    let state = TempDir::new("broken-signal");

    let status = run_child(
        "recorder::tests::processes::unix::the_broken_signal_test_s_child_records_a_panicking_extension_and_raises_sigterm",
        &state,
    );

    assert_eq!(status.signal(), Some(signal_hook::consts::SIGTERM));
    let lines = log_lines(&state, "broken");
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0]["interrupted"], true);
    assert!(lines[0].get("facts").is_none(), "{}", lines[0]);
}

/// Runs only as the child of the broken-signal test, which sets [`CHILD`].
/// It starts the log, records an extension whose `write` panics, and raises
/// SIGTERM, which the log's thread answers.
#[test]
fn the_broken_signal_test_s_child_records_a_panicking_extension_and_raises_sigterm() {
    if !is_child() {
        return;
    }
    let _log = start();
    typed(
        &Command::new("broken"),
        &["broken".into()],
        Spelling::COLONS,
    );
    crate::extend(|_: &mut super::super::Broken| {});
    signal_hook::low_level::raise(signal_hook::consts::SIGTERM).unwrap();
    std::thread::sleep(Duration::from_secs(10));
    panic!("SIGTERM did not end the process");
}

#[test]
fn a_signal_ends_the_process_while_a_slow_change_holds_the_log() {
    let state = TempDir::new("slow-change");
    let waited = std::time::Instant::now();

    let status = run_child(
        "recorder::tests::processes::unix::the_slow_change_test_s_child_raises_sigterm_inside_a_change_that_sleeps",
        &state,
    );

    assert_eq!(status.signal(), Some(signal_hook::consts::SIGTERM));
    assert!(waited.elapsed() < Duration::from_secs(5));
    assert!(!state.path().join("slow").join("usage.jsonl").exists());
}

/// Runs only as the child of the slow-change test, which sets [`CHILD`]. It
/// starts the log and raises SIGTERM from inside a change to an extension,
/// which then sleeps while it holds the log's lock.
#[test]
fn the_slow_change_test_s_child_raises_sigterm_inside_a_change_that_sleeps() {
    if !is_child() {
        return;
    }
    let _log = start();
    typed(&Command::new("slow"), &["slow".into()], Spelling::COLONS);
    crate::extend(|_: &mut super::super::Broken| {
        signal_hook::low_level::raise(signal_hook::consts::SIGTERM).unwrap();
        std::thread::sleep(Duration::from_secs(10));
    });
    panic!("SIGTERM did not end the process");
}

#[test]
fn a_tool_started_with_sigint_ignored_survives_sigint_and_writes_its_line_at_the_end() {
    let state = TempDir::new("sigint-ignored");

    let status = run_with_sigint_ignored(
        "recorder::tests::processes::unix::the_sigint_ignored_test_s_child_raises_sigint",
        &state,
    );

    assert_eq!(status.code(), Some(0), "the tool ended with {status:?}");
    let lines = log_lines(&state, "patient");
    assert_eq!(lines.len(), 1);
    assert_ne!(lines[0]["interrupted"], true);
}

/// Runs only as the child of the SIGINT-ignored test, which starts it with
/// SIGINT ignored. It starts the log, raises SIGINT, and writes the line
/// when it drops the guard.
#[test]
fn the_sigint_ignored_test_s_child_raises_sigint() {
    if !is_child() {
        return;
    }
    let log = start();
    typed(
        &Command::new("patient"),
        &["patient".into()],
        Spelling::COLONS,
    );
    signal_hook::low_level::raise(signal_hook::consts::SIGINT).unwrap();
    std::thread::sleep(Duration::from_millis(200));
    drop(log);
}

#[test]
fn a_tool_started_with_sigint_ignored_still_tells_a_hand_over_that_the_log_handles_interrupts() {
    let state = TempDir::new("sigint-ignored-listens");

    let status = run_with_sigint_ignored(
        "recorder::tests::processes::unix::the_listens_test_s_child_reads_what_the_log_took",
        &state,
    );

    assert_eq!(status.code(), Some(0), "the child ended with {status:?}");
}

/// Runs only as the child of the listens test, which starts it with SIGINT
/// ignored. The log's thread takes SIGTERM alone, and the observer still
/// answers that it handles interrupts, so a hand-over leaves SIGINT ignored.
#[test]
fn the_listens_test_s_child_reads_what_the_log_took() {
    if !is_child() {
        return;
    }
    let _log = start();
    assert!(crumbkit_signal::is_ignored(signal_hook::consts::SIGINT));
    assert!(!crumbkit_signal::is_ignored(signal_hook::consts::SIGTERM));
    assert!(crate::recorder::listens());
    assert!(crumbkit::events::handles_interrupt());
}

/// Runs the test `name` of this test binary as a child under sh, which
/// ignores SIGINT before it runs the binary, with the log's state in
/// `state`, and returns how the child ended.
#[expect(
    clippy::disallowed_methods,
    reason = "the test runs this test binary again under sh, which ignores SIGINT; the run still has no deadline of its own"
)]
fn run_with_sigint_ignored(name: &str, state: &TempDir) -> std::process::ExitStatus {
    #[expect(
        clippy::disallowed_methods,
        reason = "the test runs this test binary again under sh, which ignores SIGINT"
    )]
    let mut child = std::process::Command::new("sh");
    child
        .args(["-c", "trap '' INT; exec \"$0\" \"$@\""])
        .arg(std::env::current_exe().unwrap())
        .args(["--exact", name])
        .env(CHILD, "1")
        .env("XDG_STATE_HOME", state.path());
    std::os::unix::process::CommandExt::process_group(&mut child, 0);
    child.status().unwrap()
}
