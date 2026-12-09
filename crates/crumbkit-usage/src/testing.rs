//! The temporary directories that the usage log's unit tests write in, the
//! command tree that the report's unit tests check records against, and the
//! log lines that they read.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use clap::{Arg, ArgAction, Command};
use jiff::Span;
use serde_json::{Value, json};
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::program::Program;
use crate::self_usage::Selection;

/// The number of temporary directories that this process has created, which
/// gives each new directory a number of its own.
static CREATED: AtomicUsize = AtomicUsize::new(0);

/// A directory under the system's temporary directory, which is deleted with
/// everything in it when the value drops. Its name holds the process id and
/// a number, so tests at the same time never share a directory. The
/// directory does not exist until a test creates it.
pub(super) struct TempDir {
    /// The directory's path.
    path: PathBuf,
}

impl TempDir {
    /// Returns a new directory path that ends with `label`.
    pub(super) fn new(label: &str) -> Self {
        let number = CREATED.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "crumbkit-usage-{}-{number}-{label}",
            std::process::id()
        ));
        Self { path }
    }

    /// Returns the directory's path.
    pub(super) fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        #[expect(
            clippy::disallowed_methods,
            reason = "the temporary directory owns its path, and deletes it when the value drops"
        )]
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

/// Returns a built tool named shelf with a global `--full`, `books list`
/// with `--all`, `--limit` and `-n`, and `books show` with ids.
pub(super) fn tree() -> Command {
    let flag = |name: &'static str| Arg::new(name).long(name).action(ArgAction::SetTrue);
    let mut tool = Command::new("shelf")
        .arg(
            Arg::new(crumbkit::ViewFlags::FULL_ID)
                .long("full")
                .global(true)
                .action(ArgAction::SetTrue),
        )
        .subcommand(
            Command::new("books")
                .subcommand(
                    Command::new("list")
                        .alias("ls")
                        .arg(flag("all"))
                        .arg(Arg::new("limit").long("limit"))
                        .arg(Arg::new("number").short('n')),
                )
                .subcommand(Command::new("show").arg(Arg::new("ids").num_args(1..))),
        );
    tool.build();
    tool
}

/// The time that the tests report at: noon UTC on 11 October 2026.
pub(super) fn now() -> SystemTime {
    crate::time::parse("2026-10-11T12:00:00Z").unwrap()
}

/// Returns the selection of the runs that ended in the `since` duration before
/// `now`, with no excluded program.
pub(super) fn selection(since: Span, now: SystemTime) -> Selection {
    Selection {
        since,
        now,
        exclude: Vec::new(),
        context: Vec::new(),
    }
}

/// Returns one line of the log for a person's run of `command` in session
/// `s1` that ended `secs` seconds before [`now`], with `fields` added.
pub(super) fn line(secs: u64, command: &str, fields: &Value) -> String {
    let at = crate::time::millis(now() - Duration::from_secs(secs));
    let mut record = json!({
        "schema": "crumbkit/usage/v1",
        "tool": "shelf",
        "at": at,
        "ms": 10,
        "caller": "person",
        "session": "0123456789abcdef",
        "args": format!("{secs:016x}"),
        "trace": "4bf92f3577b34da6a3ce929d0e0e4736",
        "run": "00f067aa0ba902b7",
        "exit": 0,
        "out_bytes": 100,
    });
    if !command.is_empty() {
        record["command"] = json!(command);
    }
    for (field, value) in fields.as_object().unwrap() {
        record[field] = value.clone();
    }
    format!("{record}\n")
}

/// Returns a log of a person's run of `books list`, a run of `books list`
/// that flightdeck marked and a run of `books show` that weigh marked, in
/// the last hour.
pub(super) fn marked_log() -> String {
    [
        line(300, "books list", &json!({})),
        line(200, "books list", &json!({"program": "flightdeck"})),
        line(100, "books show", &json!({"program": "weigh"})),
    ]
    .concat()
}

/// Returns the selection of the last day that leaves out flightdeck's runs.
pub(super) fn without_flightdeck() -> Selection {
    Selection {
        since: Span::new().days(1),
        now: now(),
        exclude: vec![Program::new("flightdeck").unwrap()],
        context: Vec::new(),
    }
}

/// The names of tools that adopt crumbkit and that crumbkit's own text
/// names elsewhere. Text that every adopting tool prints, or copies into its
/// generated docs, gives examples that name none of them.
const TOOLS: [&str; 4] = ["board", "deadband", "flightdeck", "starmap"];

/// Returns the first tool of [`TOOLS`] that `text` names as a whole word,
/// in any case, or `None` when it names none.
pub(super) fn named_tool(text: &str) -> Option<&'static str> {
    let words: Vec<String> = text
        .split(|c: char| !c.is_ascii_alphanumeric())
        .map(str::to_ascii_lowercase)
        .collect();
    TOOLS
        .into_iter()
        .find(|tool| words.iter().any(|word| word == tool))
}
