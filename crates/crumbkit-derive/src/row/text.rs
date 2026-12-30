//! Checks the fields that give `text`, which `TEXT_COLUMNS` holds.

use super::{Decision, Piece, RowType};

/// Returns whether any field of the row itself gives `text`, so the row's
/// text shows only the fields that give it.
pub(super) fn is_given(row: &RowType) -> bool {
    row.text.iter().any(|piece| matches!(piece, Piece::Name(_)))
}

/// Refuses a row whose text would hide its problem or its warning, because
/// some field gives `text` and the field that decides does not.
pub(super) fn check(row: &RowType) -> syn::Result<()> {
    if !is_given(row) {
        return Ok(());
    }
    let hidden = |decision: &&Decision| {
        !row.text
            .iter()
            .any(|piece| matches!(piece, Piece::Name(name) if *name == decision.name))
    };
    for (noun, decision) in [("problem", &row.problem), ("warning", &row.warning)] {
        if let Some(Decision { field, key, .. }) = decision.as_ref().filter(hidden) {
            return Err(syn::Error::new_spanned(
                field,
                format!(
                    "the field `{field}` gives `{key}` without `text`, and the row's text shows only the fields that give `text`, so it would hide the {noun}"
                ),
            ));
        }
    }
    Ok(())
}
