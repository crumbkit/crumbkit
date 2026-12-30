//! Tests for the `text` key, which writes `TEXT_COLUMNS` (ADR-0313).

use quote::quote;

use super::{expanded, refusal};

#[test]
fn a_text_key_writes_the_fields_serialized_name_in_text_columns() {
    let output = expanded(quote! {
        #[serde(rename_all = "camelCase")]
        struct Process {
            #[row(column, text)]
            name: String,
            #[row(column)]
            pid: u32,
            #[row(text, uncut)]
            listen_address: String,
        }
    });
    for expected in [
        quote! { const COLUMNS: &'static [&'static str] = &["name", "pid"]; },
        quote! { const TEXT_COLUMNS: &'static [&'static str] = &["name", "listenAddress"]; },
        quote! { const UNCUT_COLUMNS: &'static [&'static str] = &["listenAddress"]; },
    ] {
        assert!(output.contains(&expected.to_string()), "{output}");
    }
}

#[test]
fn a_type_without_a_text_key_writes_no_text_columns() {
    let output = expanded(quote! { struct Shelf { #[row(column)] id: u32 } });

    assert!(!output.contains("TEXT_COLUMNS"), "{output}");
}

#[test]
fn a_text_key_beside_a_flattened_field_splices_the_columns_that_the_text_of_its_type_shows() {
    let output = expanded(quote! {
        struct File {
            #[row(column, text)]
            path: String,
            #[row(column)]
            id: u32,
            #[serde(flatten)]
            #[row(flatten)]
            stats: Stats,
        }
    });
    for expected in [
        quote! {
            const __TEXT_COLUMNS: [&'static str; 1 + ::crumbkit::__text_columns::<Stats>().len()] =
                ::crumbkit::__row_columns(&[&["path"], ::crumbkit::__text_columns::<Stats>()]);
        },
        quote! { const TEXT_COLUMNS: &'static [&'static str] = &__TEXT_COLUMNS; },
    ] {
        assert!(output.contains(&expected.to_string()), "{output}");
    }
}

#[test]
fn a_row_without_a_text_key_names_text_columns_only_when_a_flattened_type_does() {
    let output = expanded(quote! {
        struct File {
            #[row(column)]
            path: String,
            #[serde(flatten)]
            #[row(flatten)]
            stats: Stats,
            #[serde(flatten)]
            #[row(flatten)]
            owner: Owner,
        }
    });
    for expected in [
        quote! {
            ::crumbkit::__row_columns(&[
                &["path"],
                ::crumbkit::__text_columns::<Stats>(),
                ::crumbkit::__text_columns::<Owner>()
            ]);
        },
        quote! {
            const TEXT_COLUMNS: &'static [&'static str] =
                if <Stats as ::crumbkit::Row>::TEXT_COLUMNS.is_empty()
                    && <Owner as ::crumbkit::Row>::TEXT_COLUMNS.is_empty()
                {
                    &[]
                } else {
                    &__TEXT_COLUMNS
                };
        },
    ] {
        assert!(output.contains(&expected.to_string()), "{output}");
    }
}

#[test]
fn each_refused_use_of_text_is_a_compile_error_that_names_the_field() {
    let cases = [
        (
            quote! { struct Book { #[row(text, text)] id: u32 } },
            "the field `id` gives `text` twice",
        ),
        (
            quote! { struct Book { #[row(children, text)] notes: Vec<String> } },
            "the field `notes` gives `children` and `text`, and a field that holds the child lines is in no column",
        ),
        (
            quote! { struct Book { #[row(flatten, text)] #[serde(flatten)] notes: Notes } },
            "the field `notes` gives `flatten` and `text`, and a flattened field takes the columns of its type and no other key",
        ),
        (
            quote! {
                struct Book {
                    #[row(column, text)] id: u32,
                    #[row(column, problem)] damage: Option<String>,
                }
            },
            "the field `damage` gives `problem` without `text`, and the row's text shows only the fields that give `text`, so it would hide the problem",
        ),
        (
            quote! {
                struct Book {
                    #[row(column, warning)] wear: Option<String>,
                    #[row(column, text)] id: u32,
                }
            },
            "the field `wear` gives `warning` without `text`, and the row's text shows only the fields that give `text`, so it would hide the warning",
        ),
    ];
    for (input, expected) in cases {
        assert_eq!(refusal(input), expected);
    }
}
