//! A tool's run maps each way it ends into a reading or a `ToolError`. The
//! tests run `/bin/sh` as the tool, so they run on Unix only.
#![cfg(unix)]

use std::path::Path;
use std::time::{Duration, Instant};

use serde::Deserialize;

use super::{ToolCall, run_tool};
use crate::{Data, SchemaId, Single, ToolError, Unreadable};

#[derive(Debug, PartialEq, Deserialize)]
struct Shown {
    id: u32,
}
impl Data for Shown {
    const SCHEMA: SchemaId = SchemaId::new("shelf", "books-show", 1);
    type Extras = Single;
}

fn shell(script: &str, wait: Duration) -> Result<crate::Answered<Shown>, ToolError> {
    run_tool::<Shown>(Path::new("/bin/sh"), ["-c", script], Instant::now() + wait)
}

#[test]
fn a_tool_that_prints_its_document_reads() {
    let answered = shell(
        r#"printf '{"schema":"shelf/books-show/v1","data":{"id":5}}'"#,
        Duration::from_secs(10),
    )
    .unwrap();
    assert_eq!(answered.envelope.data, Shown { id: 5 });
    assert_eq!(answered.exit, 0);
}

#[test]
fn a_tool_that_prints_its_failure_and_exits_2_is_failed_with_its_stderr_tail() {
    let refused = shell(
        r#"printf '{"schema":"shelf/failure/v1","code":"shelf::books::not_found","message":"m","recovery":{"kind":"retry"}}'; echo 'oh no' >&2; exit 2"#,
        Duration::from_secs(10),
    )
    .unwrap_err();
    let ToolError::Failed {
        status,
        failure,
        stderr_tail,
    } = refused
    else {
        panic!("a failure is Failed: {refused:?}")
    };
    assert_eq!(
        (status, failure.code.as_str()),
        (2, "shelf::books::not_found")
    );
    assert_eq!(stderr_tail, b"oh no\n");
}

#[test]
fn a_tool_past_its_deadline_is_timed_out() {
    let refused = shell("sleep 30", Duration::from_millis(200)).unwrap_err();
    assert!(matches!(refused, ToolError::TimedOut), "{refused:?}");
}

#[test]
fn a_tool_over_its_output_limit_is_stopped() {
    let refused = ToolCall::new("/bin/sh")
        .args(["-c", "while :; do echo xxxxxxxxxxxxxxxx; done"])
        .stdout_limit(1024)
        .run::<Shown>(Instant::now() + Duration::from_secs(10))
        .unwrap_err();
    assert!(
        matches!(refused, ToolError::OverLimit { limit: 1024 }),
        "{refused:?}"
    );
}

#[test]
fn a_tool_that_a_signal_ends_is_signalled() {
    let refused = shell("kill -9 $$", Duration::from_secs(10)).unwrap_err();
    assert!(
        matches!(refused, ToolError::Signalled { signal: 9, .. }),
        "{refused:?}"
    );
}

#[test]
fn a_program_that_cannot_start_is_a_start_error() {
    let refused = run_tool::<Shown>(
        Path::new("/nonexistent/crumbkit-client-tool"),
        ["x"],
        Instant::now() + Duration::from_secs(10),
    )
    .unwrap_err();
    assert!(matches!(refused, ToolError::Start(_)), "{refused:?}");
}

#[test]
fn a_tool_that_prints_nothing_is_unreadable_as_empty() {
    let refused = shell("exit 0", Duration::from_secs(10)).unwrap_err();
    assert!(
        matches!(
            refused,
            ToolError::Unreadable {
                why: Unreadable::Empty,
                ..
            }
        ),
        "{refused:?}"
    );
}

#[test]
fn the_call_passes_its_environment_and_directory() {
    let answered = ToolCall::new("/bin/sh")
        .args([
            "-c",
            r#"[ "$(pwd -P)" = "$(cd / && pwd -P)" ] && printf '{"schema":"shelf/books-show/v1","data":{"id":%s}}' "$ID""#,
        ])
        .env_clear()
        .env("ID", "9")
        .current_dir("/")
        .run::<Shown>(Instant::now() + Duration::from_secs(10))
        .unwrap();
    assert_eq!(answered.envelope.data, Shown { id: 9 });
}
