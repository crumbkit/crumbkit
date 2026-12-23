//! The tests that need a disposition set at start run this test binary
//! again under `sh`, which sets the disposition and then runs it.

use std::process::{Command, ExitStatus};

use super::is_ignored;

/// The variable that tells the test's process to act as the child.
const CHILD: &str = "CRUMBKIT_SIGNAL_CHILD";

/// Reports whether this process runs as the child of a test.
fn is_child() -> bool {
    #[expect(
        clippy::disallowed_methods,
        reason = "the test tells its child process to run through the environment"
    )]
    std::env::var_os(CHILD).is_some()
}

/// Runs the test named `test` of this test binary as a child, after `sh`
/// sets SIGHUP's disposition with `trap`, and returns how it ended.
#[expect(
    clippy::disallowed_methods,
    reason = "a signal test runs this test binary again under sh as the child, which ends by the test's signal; the run still has no deadline of its own"
)]
fn run_child(test: &str, trap: &str) -> ExitStatus {
    #[expect(
        clippy::disallowed_methods,
        reason = "the test runs its own binary again under sh"
    )]
    let mut sh = Command::new("sh");
    sh.arg("-c")
        .arg(format!("trap {trap} HUP; exec \"$0\" \"$@\""))
        .arg(std::env::current_exe().unwrap())
        .args(["--exact", test, "--nocapture"])
        .env(CHILD, "1")
        .status()
        .unwrap()
}

#[test]
fn sighup_reads_ignored_when_the_process_started_with_it_ignored() {
    if is_child() {
        assert!(is_ignored(libc::SIGHUP));
        return;
    }

    let status = run_child(
        "tests::sighup_reads_ignored_when_the_process_started_with_it_ignored",
        "''",
    );

    assert!(status.success(), "the child ended with {status:?}");
}

#[test]
fn sighup_reads_not_ignored_when_the_process_started_with_its_default_action() {
    if is_child() {
        assert!(!is_ignored(libc::SIGHUP));
        return;
    }

    let status = run_child(
        "tests::sighup_reads_not_ignored_when_the_process_started_with_its_default_action",
        "-",
    );

    assert!(status.success(), "the child ended with {status:?}");
}

#[test]
fn zero_is_not_a_signal_and_reads_not_ignored() {
    assert!(!is_ignored(0));
}
