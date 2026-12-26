use std::ffi::{OsStr, OsString};
use std::path::Path;
use std::time::{Duration, Instant};

use super::{Git, GitError, GitOutput, QUIET};
use crate::Status;

/// Returns the value that `command` sets for `name`, when it sets one.
fn set(command: &std::process::Command, name: &str) -> Option<OsString> {
    command
        .get_envs()
        .find(|(key, _)| *key == OsStr::new(name))
        .and_then(|(_, value)| value.map(OsStr::to_owned))
}

#[test]
fn the_command_runs_git_in_the_folder_with_the_arguments() {
    let command = Git::new().dir("/some/repo").command(["status", "--short"]);
    assert_eq!(command.get_program(), "git");
    let args: Vec<&OsStr> = command.get_args().collect();
    assert_eq!(args, ["-C", "/some/repo", "status", "--short"]);
}

#[test]
fn without_a_folder_the_command_holds_only_the_arguments() {
    let command = Git::new().program("/opt/git/bin/git").command(["log"]);
    assert_eq!(command.get_program(), "/opt/git/bin/git");
    let args: Vec<&OsStr> = command.get_args().collect();
    assert_eq!(args, ["log"]);
    assert_eq!(command.get_current_dir(), None::<&Path>);
}

#[test]
fn the_command_sets_every_quiet_variable() {
    let command = Git::new().command(["fetch"]);
    for (name, value) in QUIET {
        assert_eq!(set(&command, name), Some(value.into()), "{name}");
    }
}

#[test]
fn a_caller_adds_variables_and_cannot_undo_a_quiet_one() {
    let command = Git::new()
        .env("GIT_SSH_COMMAND", "ssh -o BatchMode=yes")
        .env("GIT_TERMINAL_PROMPT", "1")
        .env("SSH_ASKPASS", "/usr/bin/my-askpass")
        .env("GIT_ASKPASS", "/usr/bin/editor-askpass")
        .command(["fetch"]);
    assert_eq!(
        set(&command, "GIT_SSH_COMMAND"),
        Some("ssh -o BatchMode=yes".into())
    );
    assert_eq!(set(&command, "GIT_TERMINAL_PROMPT"), Some("0".into()));
    assert_eq!(set(&command, "SSH_ASKPASS"), Some("false".into()));
    assert_eq!(set(&command, "GIT_ASKPASS"), Some("false".into()));
}

#[test]
fn the_c_locale_is_set_only_when_asked_for() {
    assert_eq!(set(&Git::new().command(["log"]), "LC_ALL"), None);
    let command = Git::new()
        .env("LC_ALL", "fr_FR")
        .c_locale()
        .command(["log"]);
    assert_eq!(set(&command, "LC_ALL"), Some("C".into()));
}

#[test]
fn the_runner_removes_no_variable() {
    let command = Git::new().command(["log"]);
    assert!(command.get_envs().all(|(_, value)| value.is_some()));
    assert_eq!(command.get_envs().count(), QUIET.len());
}

#[test]
fn debug_names_the_variables_and_hides_their_values() {
    let git = Git::new().env("GIT_CONFIG_VALUE_0", "Authorization: Bearer abc123");
    let shown = format!("{git:?}");
    assert!(shown.contains("GIT_CONFIG_VALUE_0"), "{shown}");
    assert!(!shown.contains("abc123"), "{shown}");
}

#[test]
fn debug_counts_the_output_and_hides_it() {
    let output = GitOutput {
        status: Status::Code(0),
        stdout: b"token-out".to_vec(),
        stderr: b"token-err!".to_vec(),
    };
    let shown = format!("{output:?}");
    assert!(
        shown.contains("9 bytes") && shown.contains("10 bytes"),
        "{shown}"
    );
    assert!(
        !shown.contains("116") && !shown.contains("token"),
        "{shown}"
    );
    for error in [
        GitError::TimedOut {
            stderr: b"token".to_vec(),
        },
        GitError::OverLimit {
            limit: 3,
            stderr: b"token".to_vec(),
        },
    ] {
        let shown = format!("{error:?}");
        assert!(shown.contains("5 bytes"), "{shown}");
        assert!(
            !shown.contains("116") && !shown.contains("token"),
            "{shown}"
        );
    }
}

/// Tests that start a child, with `sh` standing in for git.
#[cfg(unix)]
mod runs {
    use std::os::unix::ffi::OsStrExt;

    use super::*;
    use crate::{Escalation, Signal};

    /// Returns a runner whose program is `sh`, so `-c <script>` stands in
    /// for git's arguments.
    fn sh() -> Git {
        Git::new().program("sh")
    }

    fn after(seconds: f64) -> Instant {
        Instant::now() + Duration::from_secs_f64(seconds)
    }

    #[test]
    fn the_child_sees_the_quiet_variables() {
        let script = r#"printf '%s %s %s %s' "$GIT_TERMINAL_PROMPT" "$GIT_ASKPASS" "$SSH_ASKPASS_REQUIRE" "$SSH_ASKPASS""#;
        let ran = sh().run(["-c", script]).unwrap();
        assert_eq!(ran.stdout, b"0 false force false");
        assert_eq!(ran.status, Status::Code(0));
        assert!(ran.success());
    }

    /// The test runner sets `CARGO_MANIFEST_DIR` for the test process, and
    /// `sh` gives no default for it, so the child sees it only by
    /// inheriting the tool's environment.
    #[test]
    fn the_child_keeps_the_tools_environment() {
        #[expect(
            clippy::disallowed_methods,
            reason = "the test compares the child's variable with the one the test runner set"
        )]
        let expected = std::env::var_os("CARGO_MANIFEST_DIR").unwrap();
        let ran = sh()
            .run(["-c", r#"printf %s "$CARGO_MANIFEST_DIR""#])
            .unwrap();
        assert_eq!(OsStr::from_bytes(&ran.stdout), expected);
    }

    #[test]
    fn a_failing_git_gives_its_status_and_standard_error() {
        let ran = sh()
            .run(["-c", "printf 'fatal: no' >&2; exit 128"])
            .unwrap();
        assert_eq!(ran.status, Status::Code(128));
        assert!(!ran.success());
        assert_eq!(ran.stderr, b"fatal: no");
    }

    #[test]
    fn standard_error_keeps_its_last_bytes() {
        let ran = sh()
            .stderr_limit(4)
            .run(["-c", "printf abcdefgh >&2"])
            .unwrap();
        assert_eq!(ran.stderr, b"efgh");
    }

    #[test]
    fn a_git_that_sleeps_past_the_deadline_times_out() {
        let started = Instant::now();
        let error = sh()
            .deadline(after(2.0))
            .run(["-c", "printf waiting >&2; sleep 30"])
            .unwrap_err();
        assert!(started.elapsed() < Duration::from_secs(10));
        match error {
            GitError::TimedOut { stderr } => assert_eq!(stderr, b"waiting"),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_git_that_prints_forever_is_stopped_at_the_limit() {
        let error = sh()
            .stdout_limit(1000)
            .deadline(after(10.0))
            .escalation(Escalation::default().step(Signal::Terminate, Duration::from_secs(1)))
            .run(["-c", "yes"])
            .unwrap_err();
        assert!(
            matches!(error, GitError::OverLimit { limit: 1000, .. }),
            "{error:?}"
        );
        assert_eq!(
            error.to_string(),
            "git printed more than 1000 bytes on standard output"
        );
    }

    #[test]
    fn a_git_that_exits_after_passing_the_limit_is_over_it() {
        let error = sh()
            .stdout_limit(10)
            .run(["-c", "printf 'aaaaaaaaaaaaaaaaaaaa'"])
            .unwrap_err();
        assert!(
            matches!(error, GitError::OverLimit { limit: 10, .. }),
            "{error:?}"
        );
    }

    #[test]
    fn output_at_the_limit_is_whole() {
        let ran = sh()
            .stdout_limit(10)
            .run(["-c", "printf 0123456789"])
            .unwrap();
        assert_eq!(ran.stdout, b"0123456789");
    }

    #[test]
    fn a_missing_program_fails_to_start() {
        let error = Git::new()
            .program("/nonexistent/crumbkit-test/git")
            .run(["status"])
            .unwrap_err();
        match error {
            GitError::Start(ref source) => {
                assert_eq!(source.kind(), std::io::ErrorKind::NotFound);
                assert_eq!(error.to_string(), "cannot start git");
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_message_never_repeats_the_arguments_or_the_output() {
        let error = sh()
            .deadline(after(0.2))
            .run(["-c", "printf 'token-abc' >&2; sleep 30 # token-xyz"])
            .unwrap_err();
        let message = error.to_string();
        assert!(!message.contains("token"), "{message}");
        assert_eq!(message, "git did not finish by its deadline");
    }
}
