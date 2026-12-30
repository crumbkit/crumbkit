//! Reads the fields that hold more than one cell: a flattened field, whose
//! type gives the row more columns, and the field of the child lines.

use syn::{Field, Ident};

use super::keys::Keys;
use super::serde::SerdeField;
use super::{ChildLines, Piece, RowType};

/// Splices the columns of the type of the field `ident`, which gives
/// `flatten`, into the row's lists, or returns the error for a field that
/// gives `flatten` where it cannot hold.
pub(super) fn read_flatten(
    row: &mut RowType,
    keys: &Keys,
    field: &Field,
    ident: &Ident,
    serde: &SerdeField,
) -> syn::Result<()> {
    let Some(span) = keys.flatten else {
        return Ok(());
    };
    if !serde.flatten {
        return Err(syn::Error::new(
            span,
            format!(
                "the field `{ident}` gives `flatten` without #[serde(flatten)], and the columns of its type are columns of the row only when serde flattens the field"
            ),
        ));
    }
    let children = keys.children.as_ref().map(|(span, _)| ("children", *span));
    if let Some((key, other)) = keys.column_key().or(children) {
        return Err(syn::Error::new(
            other,
            format!(
                "the field `{ident}` gives `flatten` and `{key}`, and a flattened field takes the columns of its type and no other key"
            ),
        ));
    }
    if row.generic {
        return Err(syn::Error::new(
            span,
            format!(
                "the field `{ident}` gives `flatten` on a generic type, and the columns of a flattened type cannot depend on the type's parameters"
            ),
        ));
    }
    for list in [
        &mut row.columns,
        &mut row.long,
        &mut row.uncut,
        &mut row.text,
    ] {
        list.push(Piece::Splice(Box::new(field.ty.clone())));
    }
    row.flattened.push(field.ty.clone());
    Ok(())
}

/// Records the field `ident` as the row's child lines, or returns the error
/// for a field that also gives a key of a column or a second children field.
pub(super) fn read_children(
    row: &mut RowType,
    keys: &Keys,
    ident: &Ident,
    name: String,
) -> syn::Result<()> {
    let Some((span, options)) = keys.children.as_ref() else {
        return Ok(());
    };
    if let Some((key, other)) = keys.column_key() {
        return Err(syn::Error::new(
            other,
            format!(
                "the field `{ident}` gives `children` and `{key}`, and a field that holds the child lines is in no column"
            ),
        ));
    }
    if let Some(first) = &row.children {
        return Err(syn::Error::new(
            *span,
            format!(
                "the fields `{}` and `{ident}` both give `children`, and a row has at most one children field",
                first.field
            ),
        ));
    }
    row.children = Some(ChildLines {
        field: ident.clone(),
        name,
        options: options.clone(),
    });
    Ok(())
}
