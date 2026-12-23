//! The usage log's tests that run this test binary again as a child
//! process, which starts the log and raises a signal in itself.

use std::fs;

use clap::Command;
use serde_json::Value;

use crate::recorder::{
    OBSERVING, RECORDER, State, child_env, ids, listens, lock, start, start_under,
    write_interrupted,
};
use crate::testing::TempDir;
use crumbkit::events::Observing;
use crumbkit::tool::{Exit, Failures};
use crumbkit::{Code, Document, Run, Sink, Spelling, Stream, Tool, ToolName, ViewFlags, stream_to};

/// Tells the usage log that the tool `command` received `args`, as
/// crumbkit's `parse` does, so the line has a tool name.
fn typed(command: &Command, args: &[std::ffi::OsString], spelling: Spelling) {
    super::super::typed(command, args, spelling);
}

// Each platform raises its own signals and runs its children through its
// own shell, so each has a file of tests.
#[cfg(unix)]
mod forward;
#[cfg(unix)]
mod forward_hand_over;
#[cfg(unix)]
mod interrupt;
#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

/// Returns the handle of a run of a tool named `tool` with every view flag
/// off, for a test that hands the terminal to a child.
fn bare_output() -> Run {
    Run::new(
        ViewFlags::new(),
        crumbkit::DryRun::default(),
        Command::new("tool"),
        &Tool::new(),
        ["tool"],
    )
    .unwrap()
}

/// The variable that tells a signal test's child process to run.
const CHILD: &str = "CRUMBKIT_USAGE_SIGNAL_CHILD";

/// Runs the test named `test` of this test binary as a child process with
/// [`CHILD`] set and the state directory `state`, and returns how it ended.
/// On Unix the child runs in a process group of its own, so a signal that
/// it sends to its process group never reaches the test runner.
#[expect(
    clippy::disallowed_methods,
    reason = "a signal test runs this test binary again as the child that receives the signal; the run still has no deadline of its own"
)]
fn run_child(test: &str, state: &TempDir) -> std::process::ExitStatus {
    #[expect(
        clippy::disallowed_methods,
        reason = "a signal test runs this test binary again as the child that receives the signal"
    )]
    let mut child = std::process::Command::new(std::env::current_exe().unwrap());
    child
        .args(["--exact", test, "--nocapture"])
        .env(CHILD, "1")
        .env("XDG_STATE_HOME", state.path());
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut child, 0);
    child.status().unwrap()
}

/// Runs the test named `test` as [`run_child`] does, with the variables
/// `env` added, and returns its output.
#[expect(
    clippy::disallowed_methods,
    reason = "a test runs this test binary again as the child whose output it reads; the run still has no deadline of its own"
)]
fn run_child_with(test: &str, state: &TempDir, env: &[(&str, &str)]) -> std::process::Output {
    #[expect(
        clippy::disallowed_methods,
        reason = "a signal test runs this test binary again as the child that receives the signal"
    )]
    let mut child = std::process::Command::new(std::env::current_exe().unwrap());
    child
        .args(["--exact", test, "--nocapture", "--test-threads", "1"])
        .env(CHILD, "1")
        .env("XDG_STATE_HOME", state.path())
        .envs(env.iter().copied());
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut child, 0);
    child.output().unwrap()
}

/// Returns the lines of the log of the tool `tool` under `state`.
fn log_lines(state: &TempDir, tool: &str) -> Vec<Value> {
    let log = fs::read_to_string(state.path().join(tool).join("usage.jsonl")).unwrap();
    log.lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

/// Reports whether this process runs as the child of a signal test.
fn is_child() -> bool {
    #[expect(
        clippy::disallowed_methods,
        reason = "a signal test tells its child process to run through the environment"
    )]
    std::env::var_os(CHILD).is_some()
}

#[test]
fn a_log_that_the_tool_s_own_variable_turns_off_drops_its_recorder_at_parse() {
    let state = TempDir::new("switched-off");

    let output = run_child_with(
        "recorder::tests::processes::the_switched_off_test_s_child_starts_the_log",
        &state,
        &[("SWITCHED_USAGE_LOG", "off")],
    );

    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        String::from_utf8_lossy(&output.stdout)
            .matches("CHILD RAN")
            .count(),
        1,
        "{output:?}"
    );
    assert!(!state.path().exists());
}

/// Runs only as the child of the switched-off test, which sets [`CHILD`]
/// and turns the log of the tool `switched` off. It starts the log, which
/// installs the observer and the signal thread before the switch is read,
/// tells it the tool's name, checks that the recorder is gone, so the run
/// gives no trace ids and no child variables, and checks that a signal
/// after that writes no line (ADR-0280).
#[test]
fn the_switched_off_test_s_child_starts_the_log() {
    if !is_child() {
        return;
    }
    let log = start();
    assert!(OBSERVING.load(std::sync::atomic::Ordering::SeqCst));
    #[cfg(unix)]
    assert!(listens());
    let command = Command::new("switched");
    typed(
        &command,
        &["switched".into()],
        Spelling::COLONS.for_tool(ToolName::new("switched")),
    );

    assert!(matches!(lock(&RECORDER).as_deref(), Some(State::Written)));
    assert!(ids().is_none());
    assert_eq!(child_env(), Vec::<(&str, String)>::new());
    // The signal thread writes the line through this function, and with the
    // recorder gone it has nothing to write.
    write_interrupted();
    assert!(matches!(lock(&RECORDER).as_deref(), Some(State::Written)));
    drop(log);
    println!("CHILD RAN");
}

#[test]
fn another_tool_s_variable_and_crumbkit_s_old_variable_leave_the_log_on() {
    let state = TempDir::new("switched-on");

    let output = run_child_with(
        "recorder::tests::processes::the_switched_on_test_s_child_starts_the_log",
        &state,
        &[("OTHER_USAGE_LOG", "off"), ("CRUMBKIT_USAGE_LOG", "off")],
    );

    assert!(output.status.success(), "{output:?}");
    assert_eq!(log_lines(&state, "switched").len(), 1);
}

/// Runs only as the child of the switched-on test, which sets [`CHILD`]
/// and turns off the log of another tool. It starts the log of the tool
/// `switched`, tells it the tool's name and ends the run, which writes the
/// line.
#[test]
fn the_switched_on_test_s_child_starts_the_log() {
    if !is_child() {
        return;
    }
    let log = start();
    let command = Command::new("switched");
    typed(
        &command,
        &["switched".into()],
        Spelling::COLONS.for_tool(ToolName::new("switched")),
    );
    drop(log);
}

#[test]
fn a_stream_that_ends_with_a_mapped_failure_records_the_declared_exit_and_its_bytes() {
    let state = TempDir::new("stream-exit");

    let status = run_child(
        "recorder::tests::processes::the_stream_exit_test_s_child_streams_one_row_and_times_out",
        &state,
    );

    assert_eq!(status.code(), Some(124));
    let lines = log_lines(&state, "watching");
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0]["exit"], 124);
    assert_eq!(lines[0]["code"], "watching::watch::timed_out");
    assert_eq!(lines[0]["out_bytes"], "NUMBER\n1\n".len());
}

/// The code of the failure that the stream-exit test's child ends with,
/// which its tool record maps to 124.
const TIMED_OUT: Code<'static> = Code::from_spelling("watching::watch::timed_out");

/// A row of the stream-exit test's child.
#[derive(serde::Serialize, schemars::JsonSchema)]
struct Numbered {
    number: u32,
}

impl crumbkit::Row for Numbered {
    const COLUMNS: &'static [&'static str] = &["number"];
}

/// The failure that the stream-exit test's child ends with.
#[derive(Debug)]
struct TimedOut;

impl std::fmt::Display for TimedOut {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the watch ran out of time")
    }
}

impl std::error::Error for TimedOut {}

impl crumbkit::Failure for TimedOut {
    fn code(&self) -> Code<'_> {
        TIMED_OUT
    }

    fn recovery(&self) -> crumbkit::Recovery {
        crumbkit::Recovery::Retry
    }
}

/// Runs only as the child of the stream-exit test, which sets [`CHILD`]. It
/// starts the log, streams one row with a tool record that maps `TIMED_OUT` to
/// 124, ends the stream with that failure, and exits with the code that the
/// stream returns.
#[test]
fn the_stream_exit_test_s_child_streams_one_row_and_times_out() {
    const TOOL: Tool = Tool::new().failures(
        Failures::new()
            .exits(&[Exit::new(124, "The watch ran out of time.").failures(&[TIMED_OUT])]),
    );
    const NUMBERS: Document<Stream<Numbered>> =
        Document::new("watching", "numbers", 1, "Each number as it arrives.");
    if !is_child() {
        return;
    }
    let log = start();
    let command = Command::new("watching");
    typed(&command, &["watching".into()], Spelling::COLONS);
    let output = Run::new(
        ViewFlags::new(),
        crumbkit::DryRun::default(),
        command,
        &TOOL,
        ["watching"],
    )
    .unwrap();
    let mut sink = Sink::new(Vec::new(), Vec::new());
    let mut streaming = stream_to(&mut sink, output, NUMBERS).unwrap();
    let _ = streaming.item(&Numbered { number: 1 });
    let code = streaming.end(Err(TimedOut));
    drop(log);
    #[expect(
        clippy::disallowed_methods,
        reason = "the child ends with the stream's exit code, which the test reads from its status"
    )]
    std::process::exit(if code == std::process::ExitCode::from(124) {
        124
    } else {
        1
    });
}

#[test]
fn a_start_after_the_tool_installed_its_own_observer_writes_the_line_and_both_hear_each_report() {
    let state = TempDir::new("own-observer");

    let status = run_child(
        "recorder::tests::processes::the_own_observer_test_s_child_installs_an_observer_and_then_starts_the_log",
        &state,
    );

    assert_eq!(status.code(), Some(0));
    let lines = log_lines(&state, "owned");
    assert_eq!(lines.len(), 1);
    assert_eq!(
        lines[0]["tolerated"],
        serde_json::json!(["owned::cache::stale"])
    );
}

/// The code that the own-observer test's child tolerates.
const STALE: Code<'static> = Code::from_spelling("owned::cache::stale");

/// An observer of the tool's own, which notes that it heard a tolerated
/// code.
struct Quiet(std::sync::atomic::AtomicBool);

impl crumbkit::events::Observer for Quiet {
    fn tolerated(&self, _code: Code<'_>) {
        self.0.store(true, std::sync::atomic::Ordering::SeqCst);
    }
}

/// The own-observer test's observer.
static QUIET: Quiet = Quiet(std::sync::atomic::AtomicBool::new(false));

/// Runs only as the child of the own-observer test. It installs [`QUIET`],
/// starts the log, gives the recorder a tool name and reports a tolerated
/// code. It exits with 3 when [`QUIET`] did not hear the code.
#[test]
fn the_own_observer_test_s_child_installs_an_observer_and_then_starts_the_log() {
    if !is_child() {
        return;
    }
    assert_eq!(crumbkit::events::observe(&QUIET), Observing::Installed);
    let log = start();
    typed(&Command::new("owned"), &["owned".into()], Spelling::COLONS);
    crumbkit::events::tolerated(STALE);
    drop(log);
    if !QUIET.0.load(std::sync::atomic::Ordering::SeqCst) {
        #[expect(
            clippy::disallowed_methods,
            reason = "the child tells the test that its own observer missed the report through its exit code"
        )]
        std::process::exit(3);
    }
}

#[test]
fn starting_the_log_again_installs_its_observer_once() {
    let state = TempDir::new("starts");

    let status = run_child(
        "recorder::tests::processes::the_starts_test_s_child_starts_the_log_four_times_and_installs_three_observers",
        &state,
    );

    assert_eq!(status.code(), Some(0));
}

/// An observer that hears nothing, which the starts test's child installs
/// three times.
struct Silent;

impl crumbkit::events::Observer for Silent {}

static SILENT: Silent = Silent;

/// Runs only as the child of the starts test. It starts the log four times,
/// and then installs three more observers, which fit only when the log took
/// one of crumbkit's four observer slots.
#[test]
fn the_starts_test_s_child_starts_the_log_four_times_and_installs_three_observers() {
    if !is_child() {
        return;
    }
    let logs = [start(), start(), start(), start()];
    for _ in 0..3 {
        assert_eq!(crumbkit::events::observe(&SILENT), Observing::Installed);
    }
    drop(logs);
}

#[test]
fn an_observer_installed_after_parse_is_installed_late() {
    let state = TempDir::new("late");

    let status = run_child(
        "recorder::tests::processes::the_late_test_s_child_parses_and_then_installs_an_observer",
        &state,
    );

    assert_eq!(status.code(), Some(0));
}

/// The command line of the late test's child, which takes no arguments.
#[derive(clap::Parser)]
#[command(name = "late")]
struct Late {}

/// Runs only as the child of the late test. It parses a command line, which
/// reports `typed`, and then installs [`SILENT`], which must be late.
#[test]
fn the_late_test_s_child_parses_and_then_installs_an_observer() {
    if !is_child() {
        return;
    }
    let sink = &mut Sink::new(Vec::new(), Vec::new());
    let _ = crumbkit::parse_to::<Late>(sink, &Tool::new(), ["late"]);

    assert_eq!(crumbkit::events::observe(&SILENT), Observing::InstalledLate);
}

#[test]
fn a_run_whose_extension_panics_while_the_line_is_written_keeps_its_exit_code() {
    let state = TempDir::new("broken-exit");

    let status = run_child(
        "recorder::tests::processes::the_broken_exit_test_s_child_records_a_panicking_extension_and_exits_with_3",
        &state,
    );

    assert_eq!(status.code(), Some(3), "the tool ended with {status:?}");
    let lines = log_lines(&state, "broken");
    assert_eq!(lines.len(), 1);
    assert!(lines[0].get("facts").is_none(), "{}", lines[0]);
}

/// Runs only as the child of the broken-exit test, which sets [`CHILD`]. It
/// starts the log, records an extension whose `write` panics, writes the
/// line by dropping the guard, and exits with 3.
#[test]
fn the_broken_exit_test_s_child_records_a_panicking_extension_and_exits_with_3() {
    if !is_child() {
        return;
    }
    let log = start();
    typed(
        &Command::new("broken"),
        &["broken".into()],
        Spelling::COLONS,
    );
    crate::extend(|_: &mut super::Broken| {});
    drop(log);
    #[expect(
        clippy::disallowed_methods,
        reason = "the child of the broken-exit test shows that it outlived the line through its exit code"
    )]
    std::process::exit(3);
}

#[test]
fn log_path_names_the_file_that_the_log_writes() {
    let state = TempDir::new("log-path");

    let status = run_child(
        "recorder::tests::processes::the_log_path_test_s_child_writes_a_line_and_reads_it_at_log_path",
        &state,
    );

    assert_eq!(
        status.code(),
        Some(0),
        "the child found no line at log_path"
    );
}

/// Runs only as the child of the log path test. It writes the line of a run
/// of the tool `pathed`, and then reads it back from the path that
/// [`crate::log_path`] returns, so it panics when the two disagree.
#[test]
fn the_log_path_test_s_child_writes_a_line_and_reads_it_at_log_path() {
    if !is_child() {
        return;
    }
    let log = start();
    typed(
        &Command::new("pathed"),
        &["pathed".into()],
        Spelling::COLONS,
    );
    drop(log);
    let path = crate::log_path("pathed").unwrap();
    let log = fs::read_to_string(path).unwrap();
    assert_eq!(log.lines().count(), 1);
}

#[test]
fn start_under_takes_no_signal() {
    if is_child() {
        let _log = start_under(|_| {});
        assert!(!listens());
        return;
    }
    let state = TempDir::new("under-no-signal");

    let status = run_child(
        "recorder::tests::processes::start_under_takes_no_signal",
        &state,
    );

    assert!(status.success(), "the tool ended with {status:?}");
}

#[test]
fn a_second_start_under_registers_nothing() {
    if is_child() {
        let _log = start_under(|_| {});
        let mut registered = false;
        let _second = start_under(|_| registered = true);
        assert!(!registered);
        return;
    }
    let state = TempDir::new("under-second");

    let status = run_child(
        "recorder::tests::processes::a_second_start_under_registers_nothing",
        &state,
    );

    assert!(status.success(), "the tool ended with {status:?}");
}

#[test]
fn the_registered_function_writes_nothing_once_the_guard_has_written() {
    if is_child() {
        let mut write = None;
        let log = start_under(|registered| write = Some(registered));
        typed(
            &Command::new("guarded"),
            &["guarded".into()],
            Spelling::COLONS,
        );
        drop(log);
        write.unwrap()();
        return;
    }
    let state = TempDir::new("under-written");

    let status = run_child(
        "recorder::tests::processes::the_registered_function_writes_nothing_once_the_guard_has_written",
        &state,
    );

    assert!(status.success(), "the tool ended with {status:?}");
    let lines = log_lines(&state, "guarded");
    assert_eq!(lines.len(), 1);
    assert_ne!(lines[0]["interrupted"], true);
}
