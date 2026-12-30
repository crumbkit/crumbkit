//! Reads the `empty` key of a field, and writes `Row::empty_cell` from the
//! keys and from the flattened fields (ADR-0318).

use proc_macro2::TokenStream;
use quote::quote;
use syn::{Ident, LitStr};

use super::RowType;
use super::keys::Keys;

/// Returns the word that the field `ident` gives its empty cells, or `None`
/// when it gives none. It refuses a word on a field that is no column, and a
/// word that reads as a cell without one.
pub(super) fn read(keys: &Keys, ident: &Ident) -> syn::Result<Option<LitStr>> {
    let Some((span, word)) = &keys.empty else {
        return Ok(None);
    };
    if keys.column.or(keys.long).or(keys.text).is_none() {
        return Err(syn::Error::new(
            *span,
            format!(
                "the field `{ident}` gives `empty` without `column`, `long` or `text`, and only a column has cells"
            ),
        ));
    }
    let refuse = |why: &str| {
        Err(syn::Error::new(
            word.span(),
            format!("the field `{ident}` gives `empty` {why}, so write a word such as `none`"),
        ))
    };
    match word.value().trim() {
        "" => refuse("a blank text, which reads as a cell without a word"),
        "-" => refuse("the text `-`, which is the cell of a field that is null or missing"),
        _ => Ok(Some(word.clone())),
    }
}

/// Writes `Row::empty_cell` for `row`, or returns `None` when no field gives
/// `empty` and the row flattens no field, so the default holds. A column of a
/// flattened field takes the word that the field's type gives it.
pub(super) fn method(row: &RowType) -> Option<TokenStream> {
    let RowType {
        krate,
        empty,
        flattened,
        ..
    } = row;
    if empty.is_empty() && flattened.is_empty() {
        return None;
    }
    let arms = empty
        .iter()
        .map(|(name, word)| quote!(#name => ::std::option::Option::Some(#word),));
    Some(quote! {
        fn empty_cell(column: &str) -> ::std::option::Option<&'static str> {
            match column {
                #(#arms)*
                _ => ::std::option::Option::None
                    #(.or_else(|| <#flattened as #krate::Row>::empty_cell(column)))*,
            }
        }
    })
}
