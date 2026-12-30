//! The view flags in the help of one leaf, which hides the flags that the
//! leaf does not offer (ADR-0016) and describes the others for a row type
//! with text columns (ADR-0313).

use clap::{Arg, Command};

use crate::ViewFlags;
use crate::help::{Leaf, LeafDocument, ViewFlag};

/// The help of `--fields` on a leaf whose text table prints the row type's
/// `Row::TEXT_COLUMNS`.
const TEXT_FIELDS_HELP: &str = "Print only these comma-separated fields, in this order. The default text prints the columns of the text table.";

/// The help of `--long` on a leaf whose text table prints the row type's
/// `Row::TEXT_COLUMNS`.
const TEXT_LONG_HELP: &str = "Add the other columns after those of the text table. The default text prints only the columns of the text table.";

/// Hides from the help of `node`, the command of `leaf`, each view flag
/// that the leaf does not offer (ADR-0016), and gives `--fields` and
/// `--long` the help that is true for its text columns when the row type
/// names them. A view flag has a `crumbkit_` id, so a tool's own argument
/// with the id `long` keeps its help.
pub(super) fn fit_view_flags(node: &mut Command, leaf: &Leaf) {
    let has_text = leaf
        .get_document()
        .is_some_and(LeafDocument::prints_text_columns);
    *node = std::mem::take(node).mut_args(|arg| {
        if !offers(leaf, arg.get_id().as_str()) {
            arg.hide(true)
        } else if has_text {
            describe(arg)
        } else {
            arg
        }
    });
}

/// Returns `arg` with the help for a leaf with text columns when it is
/// `--fields` or `--long` with crumbkit's own help. A tool that defines the
/// view flags in its own parser keeps the help it wrote.
fn describe(arg: Arg) -> Arg {
    let help = arg.get_help().map(ToString::to_string);
    match (arg.get_id().as_str(), help.as_deref()) {
        (ViewFlags::FIELDS_ID, Some(ViewFlags::FIELDS_HELP)) => arg.help(TEXT_FIELDS_HELP),
        (ViewFlags::LONG_ID, Some(ViewFlags::LONG_HELP)) => arg.help(TEXT_LONG_HELP),
        _ => arg,
    }
}

/// Reports whether `leaf` offers the flag whose argument id is `id`. Every
/// flag that is not a view flag counts as offered.
pub(super) fn offers(leaf: &Leaf, id: &str) -> bool {
    ViewFlag::from_id(id).is_none_or(|flag| leaf.offers(flag))
}
