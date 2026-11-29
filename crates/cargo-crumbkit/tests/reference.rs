//! The test that keeps cargo-crumbkit's checked-in command reference in
//! step with the help of the built binary.
//!
//! crumbkit-test's `check_command_reference` runs `<binary> commands list`,
//! but cargo passes the subcommand's name as the first argument, so
//! cargo-crumbkit's commands sit under `crumbkit`. This test runs
//! `cargo-crumbkit crumbkit commands list --all --json --full` and renders
//! the output with crumbkit-markdown, as that check does.

use std::fs;
use std::io::Read;
use std::path::Path;
use std::process::{Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use crumbkit_durable::{Mode, write_atomically};
use snapbox::assert::{Action, DEFAULT_ACTION_ENV};
use snapbox::{Assert, Data};

/// The reference that cargo-crumbkit checks in.
const REFERENCE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/docs/commands.md");

/// The arguments that ask cargo-crumbkit for the document of every command.
const ARGS: [&str; 6] = ["crumbkit", "commands", "list", "--all", "--json", "--full"];

/// The time a run has to end before the test stops it, which is the limit
/// that crumbkit-test's checks give each run of a tool's binary.
const TIMEOUT: Duration = Duration::from_secs(10);

/// What a run that ended within its timeout wrote and exited with.
struct Ran {
    status: ExitStatus,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

#[test]
fn the_checked_in_command_reference_matches_the_help_of_the_built_binary() {
    let line = format!("cargo-crumbkit {}", ARGS.join(" "));
    // The run gets a cleared environment and fresh XDG directories, as
    // `check_command_reference` gives it, so the person's configuration
    // cannot change the help.
    let xdg = tempfile::tempdir().unwrap();
    #[expect(
        clippy::disallowed_methods,
        reason = "the test runs the built binary as cargo runs a subcommand"
    )]
    let mut command = Command::new(env!("CARGO_BIN_EXE_cargo-crumbkit"));
    command
        .args(ARGS)
        .env_clear()
        .env("HOME", xdg.path())
        .env("XDG_CONFIG_HOME", xdg.path().join("config"))
        .env("XDG_DATA_HOME", xdg.path().join("data"))
        .env("XDG_STATE_HOME", xdg.path().join("state"))
        .env("XDG_CACHE_HOME", xdg.path().join("cache"));
    let ran = run(&line, command, TIMEOUT).unwrap_or_else(|problem| panic!("{problem}"));
    assert!(
        ran.status.success(),
        "{line}: the run must exit with code 0, and it ends with {} after writing this to standard error:\n{}",
        ran.status,
        String::from_utf8_lossy(&ran.stderr)
    );
    let reference = crumbkit_markdown::render(&ran.stdout)
        .unwrap_or_else(|error| panic!("{line}: the reference cannot be written: {error}"));
    let assert = Assert::new().action_env(DEFAULT_ACTION_ENV);
    if let Err(problem) = compare(&assert, &line, reference.text(), Path::new(REFERENCE)) {
        panic!("{problem}");
    }
}

// RUST-10: this test copies what crumbkit-test's `check_command_reference`
// does, because that function runs `<binary> commands list` with no
// arguments before `commands`. The copy keeps the check's environment, its
// timeout, its reading of `SNAPSHOTS` and its atomic overwrite, but three
// gaps remain:
//
// - A later change to the shared check, such as a new variable that its
//   runs set or a new rule for golden files, does not reach this test.
// - The kill at the timeout stops only the run's own process, as in the
//   shared check, so a process that the run started can keep running.
// - The timeout test runs on Unix only, because it runs `sleep`.
//
// The replacement is `check_command_reference` taking the arguments that
// come before `commands list`, such as `["crumbkit"]`, which is a public
// change to crumbkit-test. This test is then deleted, and cargo-crumbkit's
// test calls that function.

/// Runs `command`, which `line` names, with a null standard input, and
/// returns what it wrote and exited with. A run that has not ended when
/// `timeout` ends is killed and returns a problem, and so does a run that
/// exited while a process that it started still held its standard output or
/// standard error open when `timeout` ended. Each problem starts with
/// `line`.
fn run(line: &str, mut command: Command, timeout: Duration) -> Result<Ran, String> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("{line}: the binary cannot start: {error}"))?;
    let started = Instant::now();
    let stdout = read_all(child.stdout.take());
    let stderr = read_all(child.stderr.take());
    let status = loop {
        let problem = match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if started.elapsed() < timeout => {
                thread::sleep(Duration::from_millis(10));
                continue;
            }
            Ok(None) => format!(
                "{line}: the run did not end within its timeout of {} seconds, so the test stopped it",
                timeout.as_secs_f64()
            ),
            Err(error) => format!("{line}: the run cannot be waited for: {error}"),
        };
        // A run that has already exited makes the kill fail, which is not a
        // second problem.
        let _ = child.kill();
        let _ = child.wait();
        return Err(problem);
    };
    let collect = |bytes: Receiver<Vec<u8>>| match bytes
        .recv_timeout(timeout.saturating_sub(started.elapsed()))
    {
        Ok(bytes) => Ok(bytes),
        Err(RecvTimeoutError::Disconnected) => Ok(Vec::new()),
        Err(RecvTimeoutError::Timeout) => Err(format!(
            "{line}: the run exited, and a process that it started still held its standard \
                 output or standard error open when its timeout of {} seconds ended",
            timeout.as_secs_f64()
        )),
    };
    Ok(Ran {
        status,
        stdout: collect(stdout)?,
        stderr: collect(stderr)?,
    })
}

/// Reads everything from `pipe` on a new thread, which sends the bytes on
/// the returned channel when the pipe closes. The test does not join the
/// thread, because a process that the run started can hold the pipe open.
fn read_all(pipe: Option<impl Read + Send + 'static>) -> Receiver<Vec<u8>> {
    let (sender, bytes) = mpsc::channel();
    if let Some(mut pipe) = pipe {
        thread::spawn(move || {
            let mut bytes = Vec::new();
            // A read that fails keeps the bytes read until then.
            let _ = pipe.read_to_end(&mut bytes);
            // The test stops listening when the timeout ends, so a failed
            // send is not a problem.
            let _ = sender.send(bytes);
        });
    }
    bytes
}

/// Compares `actual`, the reference that `line` rendered, with the file
/// `file` through `assert`, as crumbkit-test's golden checks compare a
/// golden file, and returns a problem that starts with `line` when the file
/// is missing or differs. `SNAPSHOTS=skip` and `SNAPSHOTS=ignore` pass a
/// differing file, as snapbox's actions do.
///
/// With `SNAPSHOTS=overwrite` it writes `file` instead, through a temporary
/// file and a rename, so a reader sees the old file or the new one in full
/// (ADR-0232), and it leaves a file whose bytes already match untouched.
fn compare(assert: &Assert, line: &str, actual: &str, file: &Path) -> Result<(), String> {
    let again = "`SNAPSHOTS=overwrite cargo test -p cargo-crumbkit --test reference` writes it";
    if assert.selected_action() == Action::Overwrite {
        if fs::read(file).is_ok_and(|current| current == actual.as_bytes()) {
            return Ok(());
        }
        return write_atomically(file, actual.as_bytes(), Mode::Umask).map_err(|error| {
            format!(
                "{line}: `{}` cannot be written: {error}: {}",
                file.display(),
                error.source
            )
        });
    }
    if !file.is_file() {
        return Err(format!(
            "{line}: `{}` is missing, and {again}",
            file.display()
        ));
    }
    let expected = Data::read_from(file, None).raw();
    assert
        .try_eq(Some(&line), Data::text(actual), expected)
        .map_err(|error| {
            format!(
                "{line}: the reference differs from `{}`, and {again} again:\n{error}",
                file.display()
            )
        })
}

#[test]
fn an_overwrite_writes_a_missing_reference() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("commands.md");
    let overwrite = Assert::new().action(Action::Overwrite);
    compare(&overwrite, "tool", "new\n", &file).unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), "new\n");
}

// The test tells an unchanged file by its inode number, which only Unix
// reports.
#[cfg(unix)]
#[test]
fn an_overwrite_leaves_a_matching_reference_untouched() {
    use std::os::unix::fs::MetadataExt as _;

    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("commands.md");
    let overwrite = Assert::new().action(Action::Overwrite);
    compare(&overwrite, "tool", "same\n", &file).unwrap();
    let before = fs::metadata(&file).unwrap().ino();
    compare(&overwrite, "tool", "same\n", &file).unwrap();
    assert_eq!(fs::metadata(&file).unwrap().ino(), before);
}

#[test]
fn skip_and_ignore_pass_a_differing_reference() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("commands.md");
    let overwrite = Assert::new().action(Action::Overwrite);
    compare(&overwrite, "tool", "old\n", &file).unwrap();
    for action in [Action::Skip, Action::Ignore] {
        compare(&Assert::new().action(action), "tool", "new\n", &file).unwrap();
    }
    assert_eq!(fs::read_to_string(&file).unwrap(), "old\n");
}

#[test]
fn a_check_fails_a_missing_or_differing_reference() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("commands.md");
    let verify = Assert::new().action(Action::Verify);
    let missing = compare(&verify, "tool", "new\n", &file).unwrap_err();
    assert!(missing.starts_with("tool: `"), "{missing}");
    assert!(
        missing.contains("` is missing, and `SNAPSHOTS=overwrite"),
        "{missing}"
    );
    let overwrite = Assert::new().action(Action::Overwrite);
    compare(&overwrite, "tool", "old\n", &file).unwrap();
    let differs = compare(&verify, "tool", "new\n", &file).unwrap_err();
    assert!(
        differs.starts_with("tool: the reference differs from `"),
        "{differs}"
    );
}

// The test runs `sleep`, which Windows does not have.
#[cfg(unix)]
#[test]
fn a_run_that_outlasts_its_timeout_fails_with_its_command_line() {
    #[expect(
        clippy::disallowed_methods,
        reason = "the test runs a program that outlasts the timeout"
    )]
    let mut command = Command::new("sleep");
    command.arg("30");
    let started = Instant::now();
    let Err(problem) = run("sleep 30", command, Duration::from_millis(200)) else {
        panic!("`sleep 30` must not end within 0.2 seconds");
    };
    assert_eq!(
        problem,
        "sleep 30: the run did not end within its timeout of 0.2 seconds, so the test stopped it"
    );
    assert!(started.elapsed() < Duration::from_secs(10));
}
