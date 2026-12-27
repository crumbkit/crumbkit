//! The arguments of `self usage`, and the flags that choose the runs a
//! report reads, which `self figures list` and `self runs list` share.

use std::path::PathBuf;
use std::time::SystemTime;

use clap::Args;
use jiff::{Span, SpanFieldwise};

use crate::facts::is_label;
use crate::program::{self, Program};
use crumbkit::Page;

/// The arguments of `<tool> self usage`: how far back the report reads,
/// the log it reads when the caller names one, the programs whose runs it
/// leaves out, and how many findings it prints.
#[derive(Args, Clone, Debug, PartialEq, Eq)]
// The doc comment is rustdoc, and clap would copy it into the help of a
// command without a description of its own.
#[command(about = None, long_about = None)]
pub struct SelfUsage {
    /// Which runs to read.
    #[command(flatten)]
    pub(crate) log: UsageLog,

    /// How many findings to print.
    #[command(flatten)]
    pub(crate) page: Page,
}

/// The flags that choose the runs that a usage report reads: how far back
/// it reads, the log it reads when the caller names one, and the programs
/// whose runs it leaves out.
#[derive(Args, Clone, Debug, PartialEq, Eq)]
// The doc comment is rustdoc, and clap would copy it into the help of a
// command without a description of its own.
#[command(about = None, long_about = None)]
pub(crate) struct UsageLog {
    /// How far back to read the usage log, such as 12h, 7d or 2w
    #[arg(long, value_name = "DURATION", default_value = "7d", value_parser = parse_since)]
    pub(crate) since: SpanFieldwise,

    /// Read this usage log instead of the tool's own
    #[arg(long, value_name = "FILE")]
    pub(crate) log: Option<PathBuf>,

    /// Leave out the runs that a program with this name marked, such as a test runner
    #[arg(
        long = "exclude-program",
        value_name = "NAME",
        value_delimiter = ',',
        value_parser = program::parse
    )]
    pub(crate) exclude_program: Vec<Program>,
}

impl UsageLog {
    /// Returns the runs that the flags select, counted back from `now`.
    pub(crate) fn selection(&self, now: SystemTime) -> Selection {
        Selection {
            since: self.since.0,
            now,
            exclude: self.exclude_program.clone(),
            context: Vec::new(),
        }
    }
}

/// The `--context` flag of `self runs list` and `self figures list`: the
/// contexts whose runs the listing keeps.
#[derive(Args, Clone, Debug, Default, PartialEq, Eq)]
// The doc comment is rustdoc, and clap would copy it into the help of a
// command without a description of its own.
#[command(about = None, long_about = None)]
pub(crate) struct ContextFilter {
    /// Keep only the runs that reported this context, such as project
    #[arg(
        long = "context",
        value_name = "LABEL",
        value_delimiter = ',',
        value_parser = context_label
    )]
    pub(crate) labels: Vec<String>,
}

impl ContextFilter {
    /// Returns `selection` with only the runs of the named contexts.
    pub(crate) fn apply(&self, mut selection: Selection) -> Selection {
        selection.context.clone_from(&self.labels);
        selection
    }
}

/// Returns the text of the label that `text` is, for clap's parser of
/// `--context`.
///
/// # Errors
///
/// Returns why `text` is refused when it is not a label.
fn context_label(text: &str) -> Result<String, String> {
    if is_label(text) {
        Ok(text.to_owned())
    } else {
        Err(
            "a context is 1 to 64 ASCII letters, digits, braces and _-./:, such as project"
                .to_owned(),
        )
    }
}

/// The runs that a report reads: those that ended in a period before a
/// time, less those that an excluded program marked.
pub(crate) struct Selection {
    /// How far back from `now` the report reads.
    pub(crate) since: Span,
    /// The time that the report counts back from.
    pub(crate) now: SystemTime,
    /// The programs whose runs the report leaves out.
    pub(crate) exclude: Vec<Program>,
    /// The contexts whose runs the report keeps, or none to keep every run.
    pub(crate) context: Vec<String>,
}

/// Reads a `--since` value in jiff's friendly duration form, such as `12h`,
/// `7d`, `2w`, `3mo`, `1y` or `1h 30m`. A negative duration, such as `-1h` or
/// `1h ago`, is refused, because it would start the report after now.
fn parse_since(text: &str) -> Result<SpanFieldwise, String> {
    let span: Span = text
        .parse()
        .map_err(|error: jiff::Error| error.to_string())?;
    if span.is_negative() {
        return Err(format!("a negative duration {text:?} starts after now"));
    }
    Ok(SpanFieldwise(span))
}
