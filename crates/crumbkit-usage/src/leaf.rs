//! The help leaf of `self usage`, whose notes name the log's file and the
//! variable that turns it off, written once here for every tool
//! (ADR-0280).

use crumbkit::help::{Effects, Leaf};

use super::self_usage::SELF_USAGE;

#[cfg(test)]
mod tests;

/// Returns the leaf of `self usage` at `path`, with `notes`, read-only
/// effects and the document [`SELF_USAGE`]. [`self_usage_leaf!`] calls it
/// with the notes that name the tool.
///
/// [`self_usage_leaf!`]: crate::self_usage_leaf
#[doc(hidden)]
#[must_use]
pub const fn self_usage_leaf(
    path: &'static [&'static str],
    notes: &'static [&'static str],
) -> Leaf {
    Leaf::new(path)
        .notes(notes)
        .effects(Effects::read_only())
        .document(SELF_USAGE)
}

/// Returns the leaf of a tool's `self usage` command for its
/// [`Help`](crumbkit::help::Help), with notes that name the tool's usage
/// log and the variable that turns the log off (ADR-0280).
///
/// The first argument is the leaf's path, such as `&["self", "usage"]`, the
/// second is the name of the tool's root command, and the third is the
/// tool's `<TOOL>_USAGE_LOG` variable, each as a string literal. The tool
/// fails to compile when the variable is not the one that the log reads for
/// that name, which is the name in capitals with `_` in place of each
/// character other than a letter, a digit and `_`, such as
/// `MY_TOOL_USAGE_LOG` for `my-tool`. The leaf has read-only effects and the
/// document [`SELF_USAGE`](crate::SELF_USAGE). Chain `.examples(..)` on it
/// to give it the tool's examples.
///
/// `-h` and `--help` of the command then print:
///
/// ```text
/// Notes:
///   The usage log is usage.jsonl in shelf's folder of the state directory, such as ~/.local/state/shelf/usage.jsonl
///   SHELF_USAGE_LOG=off turns shelf's usage log off, and so does any value other than 1, on, true or yes
/// ```
///
/// ```
/// use crumbkit::help::{Example, Leaf};
///
/// const SELF_USAGE: Leaf =
///     crumbkit_usage::self_usage_leaf!(&["self", "usage"], "shelf", "SHELF_USAGE_LOG")
///         .examples(&[Example::new(&[], "Report the findings of the last 7 days")]);
///
/// assert!(SELF_USAGE.get_notes()[1].starts_with("SHELF_USAGE_LOG=off"));
/// ```
///
/// A variable that the log does not read for the tool's name fails the
/// build:
///
/// ```compile_fail
/// const SELF_USAGE: crumbkit::help::Leaf =
///     crumbkit_usage::self_usage_leaf!(&["self", "usage"], "shelf", "OTHER_USAGE_LOG");
/// ```
#[macro_export]
macro_rules! self_usage_leaf {
    ($path:expr, $tool:literal, $variable:literal $(,)?) => {{
        const _: () = ::core::assert!(
            $crate::__private::is_usage_variable($tool, $variable),
            concat!(
                $variable,
                " is not the variable that turns off the usage log of ",
                $tool
            ),
        );
        $crate::__private::self_usage_leaf(
            $path,
            &[
                concat!(
                    "The usage log is usage.jsonl in ",
                    $tool,
                    "'s folder of the state directory, such as ~/.local/state/",
                    $tool,
                    "/usage.jsonl"
                ),
                concat!(
                    $variable,
                    "=off turns ",
                    $tool,
                    "'s usage log off, and so does any value other than 1, on, true or yes"
                ),
            ],
        )
    }};
}
