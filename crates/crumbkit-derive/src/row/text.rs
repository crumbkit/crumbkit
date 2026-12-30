//! Checks the fields that give `text`, and writes `TEXT_COLUMNS` from them
//! and from the flattened fields (ADR-0313).

use proc_macro2::TokenStream;
use quote::{format_ident, quote};

use super::write::List;
use super::{Decision, Piece, RowType};

/// Returns whether any field of the row itself gives `text`, so the row's
/// text shows only the fields that give it.
fn is_given(row: &RowType) -> bool {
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

/// The `TEXT_COLUMNS` of a row, as the impl holds it.
pub(super) struct TextColumns {
    /// The associated constant.
    pub(super) item: TokenStream,
    /// The constant that builds the list when the row flattens a field.
    pub(super) constant: Option<TokenStream>,
}

impl TextColumns {
    /// Writes the text columns of `row`, or returns `None` for a row that
    /// gives no `text` and flattens no field, whose text shows `COLUMNS`.
    ///
    /// The row's own fields and the type of each flattened field follow one
    /// rule: each gives its text columns, or its `COLUMNS` when it names
    /// none. When neither the row nor a flattened type names any, the list
    /// is empty, so the row is one without text columns.
    pub(super) fn new(row: &RowType) -> Option<Self> {
        let RowType {
            krate, flattened, ..
        } = row;
        let given = is_given(row);
        if !given && flattened.is_empty() {
            return None;
        }
        let pieces = if given { &row.text } else { &row.columns };
        let List { value, constant } = List::joined(
            &format_ident!("TEXT_COLUMNS"),
            pieces,
            krate,
            |ty| quote!(#krate::__text_columns::<#ty>()),
        );
        let value = if given {
            value
        } else {
            quote! {
                if #(<#flattened as #krate::Row>::TEXT_COLUMNS.is_empty())&&* {
                    &[]
                } else {
                    #value
                }
            }
        };
        Some(Self {
            item: quote!(const TEXT_COLUMNS: &'static [&'static str] = #value;),
            constant,
        })
    }
}
