//! Writes the `impl Row` of a type from what the derive read.

use proc_macro2::{Literal, TokenStream};
use quote::{format_ident, quote};
use syn::{DeriveInput, Path, Type};

use super::{ChildLines, Decision, Piece, RowType, text};

/// Writes the `impl Row` of `input` from what `row` says about it.
pub(super) fn write(input: &DeriveInput, row: &RowType) -> TokenStream {
    let name = &input.ident;
    let (impl_generics, type_generics, where_clause) = input.generics.split_for_impl();
    let RowType {
        krate,
        whole,
        columns,
        long,
        uncut,
        text,
        flattened,
        remote,
        fields,
        problem,
        warning,
        children,
        ..
    } = row;
    let problem = decision(problem.as_ref(), &quote!(#krate::Problem));
    let warning = decision(warning.as_ref(), &quote!(#krate::Warning));
    let children = children.as_ref().map(|children| {
        let children = child_lines(children, krate);
        quote! {
            const CHILDREN: ::std::option::Option<#krate::Children<Self>> =
                ::std::option::Option::Some(#children);
        }
    });
    let whole = whole.then(|| {
        quote!(
            const WHOLE: bool = true;
        )
    });
    let gives_text = text::is_given(row);
    let lists = [
        List::new("COLUMNS", columns, krate),
        List::new("LONG_COLUMNS", long, krate),
        List::new("UNCUT_COLUMNS", uncut, krate),
    ];
    let [columns, long, uncut] = lists.each_ref().map(|list| &list.value);
    let text = gives_text.then(|| List::new("TEXT_COLUMNS", text, krate));
    let text_columns = text.as_ref().map(|List { value, .. }| {
        quote!(
            const TEXT_COLUMNS: &'static [&'static str] = #value;
        )
    });
    let target = remote
        .as_ref()
        .map_or_else(|| quote!(#name #type_generics), |remote| quote!(#remote));
    let impl_generics = remote.is_none().then_some(impl_generics);
    let where_clause = remote.is_none().then_some(where_clause);
    let impl_row = quote! {
        #[automatically_derived]
        impl #impl_generics #krate::Row for #target #where_clause {
            const COLUMNS: &'static [&'static str] = #columns;
            const LONG_COLUMNS: &'static [&'static str] = #long;
            const UNCUT_COLUMNS: &'static [&'static str] = #uncut;
            const PROBLEM: ::std::option::Option<#krate::Problem<Self>> = #problem;
            const WARNING: ::std::option::Option<#krate::Warning<Self>> = #warning;
            #text_columns
            #children
            #whole
        }
    };
    // The mirror's fields are never read and the mirror is never built,
    // so a function that moves each field into a new mirror stops the
    // dead_code warnings for them.
    let mirror_use = remote.as_ref().map(|_| {
        quote! {
            const _: fn(#name) -> #name = |row| #name { #(#fields: row.#fields),* };
        }
    });
    if flattened.is_empty() {
        return quote!(#impl_row #mirror_use);
    }
    let spliced = lists
        .iter()
        .chain(&text)
        .filter_map(|list| list.constant.as_ref());
    let unset = flattened.iter().map(|ty| unset_assertions(ty, krate));
    let unnamed = flattened
        .iter()
        .filter(|_| !gives_text)
        .map(|ty| no_text_assertion(ty, krate));
    quote! {
        const _: () = {
            #(#spliced)*
            #(#unset)*
            #(#unnamed)*
            #impl_row
        };
        #mirror_use
    }
}

/// One of the column lists, as the impl holds it.
struct List {
    /// The value of the list's associated constant.
    value: TokenStream,
    /// The constant that builds the list when a flattened field splices
    /// its type's list in, or `None` for a list of names alone.
    constant: Option<TokenStream>,
}

impl List {
    /// Writes the list `item`, which holds `pieces`.
    fn new(item: &str, pieces: &[Piece], krate: &Path) -> Self {
        let item = format_ident!("{item}");
        if pieces.iter().all(|piece| matches!(piece, Piece::Name(_))) {
            let names = pieces.iter().filter_map(|piece| match piece {
                Piece::Name(name) => Some(name),
                Piece::Splice(_) => None,
            });
            return Self {
                value: quote!(&[#(#names),*]),
                constant: None,
            };
        }
        // Consecutive names make one part, and each spliced list is a part.
        let mut parts: Vec<TokenStream> = Vec::new();
        let mut names: Vec<&String> = Vec::new();
        let mut count = 0_usize;
        let mut spliced: Vec<TokenStream> = Vec::new();
        let flush = |names: &mut Vec<&String>, parts: &mut Vec<TokenStream>| {
            if !names.is_empty() {
                let group = names.drain(..);
                parts.push(quote!(&[#(#group),*]));
            }
        };
        for piece in pieces {
            match piece {
                Piece::Name(name) => {
                    names.push(name);
                    count += 1;
                }
                Piece::Splice(ty) => {
                    flush(&mut names, &mut parts);
                    parts.push(quote!(<#ty as #krate::Row>::#item));
                    spliced.push(quote!(<#ty as #krate::Row>::#item.len()));
                }
            }
        }
        flush(&mut names, &mut parts);
        let local = format_ident!("__{item}");
        let count = Literal::usize_unsuffixed(count);
        Self {
            value: quote!(&#local),
            constant: Some(quote! {
                const #local: [&'static str; #count #(+ #spliced)*] =
                    #krate::__row_columns(&[#(#parts),*]);
            }),
        }
    }
}

/// Returns the assertions that fail the build when the flattened type `ty`
/// sets `PROBLEM`, `WARNING` or `CHILDREN`, which the row would drop.
fn unset_assertions(ty: &Type, krate: &Path) -> TokenStream {
    let shown = quote!(#ty).to_string();
    let assertions = ["PROBLEM", "WARNING", "CHILDREN"].map(|item| {
        let item = format_ident!("{item}");
        let message = format!(
            "the flattened type `{shown}` sets {item}, and the row that flattens it would drop the setting, so set it on the outer row"
        );
        quote!(::std::assert!(<#ty as #krate::Row>::#item.is_none(), #message);)
    });
    quote!(const _: () = { #(#assertions)* };)
}

/// Returns the assertion that fails the build when the flattened type `ty`
/// sets `TEXT_COLUMNS` and the row that flattens it names no text column,
/// because the row's text would then show the type's text columns and none
/// of the row's own, or drop the setting.
fn no_text_assertion(ty: &Type, krate: &Path) -> TokenStream {
    let shown = quote!(#ty).to_string();
    let message = format!(
        "the flattened type `{shown}` sets TEXT_COLUMNS, and the row that flattens it names no text column, so mark the fields that the row's text shows with `text`"
    );
    quote!(
        const _: () = {
            ::std::assert!(<#ty as #krate::Row>::TEXT_COLUMNS.is_empty(), #message);
        };
    )
}

/// Returns the value of `PROBLEM` or `WARNING`, built with the `field` or
/// `by` constructor of `kind`, or `None` when no field decides.
fn decision(decision: Option<&Decision>, kind: &TokenStream) -> TokenStream {
    let Some(Decision { name, by, .. }) = decision else {
        return quote!(::std::option::Option::None);
    };
    if let Some(by) = by {
        quote!(::std::option::Option::Some(#kind::by(#name, #by)))
    } else {
        quote!(::std::option::Option::Some(#kind::field(#name)))
    }
}

/// Returns the `Children` value that the field's `children` options build,
/// with one call for each option the field gave.
fn child_lines(children: &ChildLines, krate: &Path) -> TokenStream {
    let ChildLines { name, options, .. } = children;
    let indent = options.indent.map(|indent| {
        let indent = Literal::u8_unsuffixed(indent);
        quote!(.indent(#indent))
    });
    let spaced = options.spaced.then(|| quote!(.spaced()));
    let help = options.help.as_ref().map(|help| quote!(.help(#help)));
    let lines = options.lines.as_ref().map(|lines| quote!(.lines(#lines)));
    let long_lines = options
        .long_lines
        .as_ref()
        .map(|lines| quote!(.long_lines(#lines)));
    quote!(#krate::Children::field(#name) #indent #spaced #help #lines #long_lines)
}
