//! The `self figures list` command, which prints the figures of each
//! command in a tool's usage log (ADR-0029).
//!
//! The tool owns the command. It adds a `figures` resource with a `list`
//! verb that takes [`SelfFigures`] to its `self` group, and its handler
//! passes the result of [`figures`] to [`finish`](crumbkit::finish) with the
//! document [`SELF_FIGURES_LIST`]:
//!
//! ```ignore
//! SelfCommand::Figures { verb: FiguresVerb::List(args) } => {
//!     let result = crumbkit_usage::figures(&mut run, &TOOL, &args);
//!     let result = Ok::<_, crumbkit::Error>(result);
//!     crumbkit::finish(run, crumbkit_usage::SELF_FIGURES_LIST, result)
//! }
//! ```
//!
//! The listing prints one row for each command that the log names, in the
//! order of its path, with the summary line of `self usage` above the
//! table:
//!
//! ```text
//! 11 runs in 1 session since 4 Oct: person 11.
//! COMMAND     RUNS  HELP_PAGES  HELP_BEFORE  FAILED  P50_OUT_BYTES  P95_OUT_BYTES
//! shelf       0     1           0            0       -              -
//! books       0     1           0            0       -              -
//! books list  3     1           0            0       512            512
//! books show  5     0           3            2       86             86
//! ```
//!
//! `cargo crumbkit weigh --usage` runs it to join each command's figures to
//! the bytes of its help and output.

use std::io::BufRead;
use std::time::SystemTime;

use clap::{Args, Command};
use schemars::JsonSchema;
use serde::Serialize;

use super::self_usage::{
    CommandFigures, ContextFilter, Selection, UsageLog, UsageSummary, open, summarize,
};
use crumbkit::{Document, Listing, Page, Run, Tool};

#[cfg(test)]
mod tests;

/// The document that `self figures list` prints: one row for each command
/// in the usage log, and the summary of the runs that it read. Its schema
/// is `crates/crumbkit-usage/schemas/self-figures-list-v1.json`, which
/// [`schemas::document_schema`](crumbkit::schemas::document_schema) builds.
pub const SELF_FIGURES_LIST: Document<Listing<FiguresRow, UsageSummary>> = Document::new(
    "crumbkit",
    "self-figures-list",
    1,
    "The figures of each command in the usage log, and a summary of the runs read.",
)
.built_in();

/// The arguments of `<tool> self figures list`: the flags of
/// `self usage` that choose the runs it reads, the contexts to keep, and
/// how many rows to print.
#[derive(Args, Clone, Debug, PartialEq, Eq)]
// The doc comment is rustdoc, and clap would copy it into the help of a
// command without a description of its own.
#[command(about = None, long_about = None)]
pub struct SelfFigures {
    /// How far back to read and which log to read.
    #[command(flatten)]
    usage: UsageLog,

    /// Which contexts to keep.
    #[command(flatten)]
    context: ContextFilter,

    /// How many commands to print.
    #[command(flatten)]
    page: Page,
}

/// The figures of one command in the usage log.
#[derive(Debug, Serialize, JsonSchema)]
pub struct FiguresRow {
    /// The command path below the tool's name, such as `books show`, or the
    /// tool's name for its root command.
    command: String,
    /// The command's figures since the start of the listing.
    #[serde(flatten)]
    figures: CommandFigures,
}

impl crumbkit::Row for FiguresRow {
    const COLUMNS: &'static [&'static str] = &[
        "command",
        "runs",
        "help_pages",
        "help_before",
        "failed",
        "p50_out_bytes",
        "p95_out_bytes",
    ];
    const LONG_COLUMNS: &'static [&'static str] = &[
        "refused",
        "p50_ms",
        "p95_ms",
        "cut_short",
        "typed_full",
        "typed_all",
        "typed_long",
    ];
}

/// Returns the figures of each command in the usage log of the tool whose
/// command `run` holds, for the runs that ended in
/// the `--since` duration before now, one page of them as `args` asks, for
/// the tool to pass to [`finish`](crumbkit::finish) with [`SELF_FIGURES_LIST`].
///
/// It reads the log that [`findings`](super::findings) reads, in the same
/// way, leaves out and counts the same records, and leaves out the runs of
/// each program that `--exclude-program` names and, when `--context` names
/// any, the runs that reported none of those contexts. The rows follow the
/// order of the command paths, with the root first under the tool's name.
/// A command that the log does not name has no row. `tool` is the
/// tool record, whose exit codes give the meaning of each exit from 3.
#[must_use]
pub fn figures(
    run: &mut Run,
    tool: &Tool,
    args: &SelfFigures,
) -> Listing<FiguresRow, UsageSummary> {
    let tool_name = run.command();
    figures_from(
        tool_name,
        tool,
        open(tool_name, &args.usage),
        &args.context.apply(args.usage.selection(SystemTime::now())),
        args.page.limit(),
    )
}

/// Returns the figures in `log` for the runs in `selection`, checked against
/// `tool`, with at most `limit` rows, as [`figures`] describes for `tool`.
fn figures_from(
    tool_name: &Command,
    tool: &Tool,
    log: Option<impl BufRead>,
    selection: &Selection,
    limit: Option<usize>,
) -> Listing<FiguresRow, UsageSummary> {
    let (report, summary) = summarize(tool_name, tool, log, selection, |_| {});
    let rows = report
        .commands
        .iter()
        .map(|figures| FiguresRow {
            command: if figures.command.is_empty() {
                tool_name.get_name().to_owned()
            } else {
                figures.command.clone()
            },
            figures: CommandFigures::of(figures, tool),
        })
        .collect();
    Listing::from_all(rows, limit)
        .described("commands")
        .summary(summary)
}
