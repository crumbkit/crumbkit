use super::*;
use crate::{Spelling, Tool};

#[test]
fn the_interrupted_failure_has_the_run_interrupted_code_and_advises_a_retry() {
    assert_eq!(
        Spelling::COLONS.spell(Interrupted.code()),
        "crumbkit::run::interrupted"
    );
    assert_eq!(Interrupted.recovery(), Recovery::Retry);
}

#[test]
fn the_interrupted_failure_exits_130_unless_the_tool_record_lists_another_exit() {
    use crate::tool::{Exit, Failures};

    const MAPPED: Tool = Tool::new().failures(Failures::new().exits(&[
        Exit::new(75, "The command was interrupted.").failures(&[codes::RUN_INTERRUPTED]),
    ]));
    assert_eq!(Tool::new().failure_exit(codes::RUN_INTERRUPTED), 130);
    assert_eq!(MAPPED.failure_exit(codes::RUN_INTERRUPTED), 75);
}

#[test]
fn a_sigterm_always_ends_the_process_and_a_sigint_outside_a_window_does_too() {
    assert_eq!(decide(signal_hook::consts::SIGTERM), Decision::End);
    assert_eq!(decide(SIGINT), Decision::End);
}

#[test]
fn clean_ups_are_kept_once_each() {
    fn one() {}
    clean_up(one);
    clean_up(one);

    let kept = CLEAN_UPS.lock().unwrap();
    let count = kept
        .iter()
        .filter(|kept| std::ptr::fn_addr_eq(**kept, one as fn()))
        .count();
    assert_eq!(count, 1);
}

#[test]
fn a_completion_run_installs_without_taking_a_signal() {
    assert_eq!(needs_listener(Observing::Installed), Ok(true));
    assert_eq!(needs_listener(Observing::InstalledLate), Ok(true));
    assert_eq!(needs_listener(Observing::Completing), Ok(false));
    assert_eq!(
        needs_listener(Observing::Full),
        Err(InstallError::ObserversFull)
    );
}

#[test]
fn taking_the_terminal_back_discards_a_ctrl_c_that_was_meant_for_the_child() {
    let pending = PENDING.get_or_init(|| Arc::new(AtomicBool::new(false)));
    pending.store(true, Ordering::SeqCst);

    Owner.taken_back();

    assert!(!pending.load(Ordering::SeqCst));
}

#[test]
fn a_taken_install_says_which_handler_to_start_under() {
    let said = InstallError::Taken.to_string();
    assert!(said.contains("another handler already ends the process on SIGINT"));
    assert!(said.contains("start_under(crumbkit::interrupt::clean_up)"));
}

/// The variable that tells this test binary, run again, to act as the tool
/// that the inherited-ignore test starts.
#[cfg(unix)]
const IGNORED_CHILD: &str = "CRUMBKIT_INTERRUPT_IGNORED_CHILD";

#[cfg(unix)]
#[test]
fn a_tool_started_with_sigint_ignored_keeps_running_after_a_sigint() {
    #[expect(
        clippy::disallowed_methods,
        reason = "the test runs this test binary again under sh, which ignores SIGINT"
    )]
    let mut child = std::process::Command::new("sh");
    child
        .args(["-c", "trap '' INT; exec \"$0\" \"$@\""])
        .arg(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "interrupt::tests::the_ignored_test_s_child_raises_sigint_on_itself",
        ])
        .env(IGNORED_CHILD, "1");
    std::os::unix::process::CommandExt::process_group(&mut child, 0);

    #[expect(
        clippy::disallowed_methods,
        reason = "the child raises SIGINT on itself and returns at once, so it needs no deadline"
    )]
    let status = child.status().unwrap();

    assert_eq!(status.code(), Some(0), "the child ended with {status:?}");
}

/// Runs only as the child of the inherited-ignore test, which starts it with
/// SIGINT ignored. The owner leaves SIGINT ignored, so the SIGINT that the
/// child raises on itself does not end it.
#[cfg(unix)]
#[test]
fn the_ignored_test_s_child_raises_sigint_on_itself() {
    #[expect(
        clippy::disallowed_methods,
        reason = "the test tells its child process to act as the tool through the environment"
    )]
    if std::env::var_os(IGNORED_CHILD).is_none() {
        return;
    }
    let _interrupts = install().unwrap();
    signal_hook::low_level::raise(SIGINT).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(200));

    assert!(crumbkit_signal::is_ignored(SIGINT));
    assert!(!crumbkit_signal::is_ignored(signal_hook::consts::SIGTERM));
    assert!(
        crate::events::handles_interrupt(),
        "the owner took SIGTERM, so no other crate may take SIGINT over the ignore"
    );
}
