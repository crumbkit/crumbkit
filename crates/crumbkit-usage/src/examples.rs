//! The help examples of `self usage`, `self figures list`, `self runs list`
//! and `self runs export`, written once here so that each tool gives the
//! same examples without copying them (ADR-0289).
//!
//! An [`Example`] holds only the words after its leaf's path, so a tool
//! names the path itself, such as `&["self", "usage"]`, and chains
//! `.examples(SELF_USAGE_EXAMPLES)` on the leaf. `.examples` replaces the
//! leaf's list, so a tool that wants another example passes its own whole
//! slice in place of the constant.

use crumbkit::help::Example;

#[cfg(test)]
mod tests;

/// The examples of `self usage`: the report of the last 7 days and the
/// report of the last day.
pub const SELF_USAGE_EXAMPLES: &[Example] = &[
    Example::new(&[], "Report the findings of the last 7 days"),
    Example::new(&["--since", "1d"], "Report the findings of the last day"),
];

/// The example of `self figures list`: the figures of each command over the
/// last 7 days.
pub const SELF_FIGURES_LIST_EXAMPLES: &[Example] = &[Example::new(
    &[],
    "Print the figures of each command over the last 7 days",
)];

/// The examples of `self runs list`: each run of the last 7 days, grouped by
/// session, and every run of the last day.
pub const SELF_RUNS_LIST_EXAMPLES: &[Example] = &[
    Example::new(&[], "Print each run of the last 7 days, grouped by session"),
    Example::new(
        &["--since", "1d", "--all"],
        "Print every run of the last day",
    ),
];

/// The examples of `self runs export`: every line of the usage log as JSON,
/// and the records after the last run that an earlier export printed.
pub const SELF_RUNS_EXPORT_EXAMPLES: &[Example] = &[
    Example::new(&["--json"], "Print every line of the usage log as JSON"),
    Example::new(
        &["--json", "--after", "00f067aa0ba902b7"],
        "Print the records after the last run that an earlier export printed",
    ),
];
