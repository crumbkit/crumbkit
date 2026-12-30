//! Tests for the `empty` key, which writes `empty_cell` (ADR-0318).

use quote::quote;

use super::{expanded, refusal};

#[test]
fn an_empty_key_writes_the_fields_serialized_name_and_its_word() {
    let output = expanded(quote! {
        #[serde(rename_all = "camelCase")]
        struct Changed {
            #[row(column)]
            site: String,
            #[row(column, empty = "none")]
            removed_people: Vec<String>,
            #[row(long, empty = "nobody")]
            teams: Vec<String>,
        }
    });
    let expected = quote! {
        fn empty_cell(column: &str) -> ::std::option::Option<&'static str> {
            match column {
                "removedPeople" => ::std::option::Option::Some("none"),
                "teams" => ::std::option::Option::Some("nobody"),
                _ => ::std::option::Option::None,
            }
        }
    };
    assert!(output.contains(&expected.to_string()), "{output}");
}

#[test]
fn a_type_without_an_empty_key_writes_no_empty_cell() {
    let output = expanded(quote! { struct Shelf { #[row(column)] id: u32 } });

    assert!(!output.contains("empty_cell"), "{output}");
}

#[test]
fn each_refused_empty_key_is_a_compile_error_that_names_the_field() {
    let cases = [
        (
            quote! { struct Shelf { #[row(empty = "none")] books: Vec<String> } },
            "the field `books` gives `empty` without `column`, `long` or `text`, and only a column has cells",
        ),
        (
            quote! { struct Shelf { #[row(column, empty = " ")] books: Vec<String> } },
            "the field `books` gives `empty` a blank text, which reads as a cell without a word, so write a word such as `none`",
        ),
        (
            quote! { struct Shelf { #[row(column, empty = "-")] books: Vec<String> } },
            "the field `books` gives `empty` the text `-`, which is the cell of a field that is null or missing, so write a word such as `none`",
        ),
        (
            quote! { struct Shelf { #[row(column, empty = "none", empty = "no")] books: Vec<String> } },
            "the field `books` gives `empty` twice",
        ),
        (
            quote! { struct Shelf { #[serde(flatten)] #[row(flatten, empty = "none")] books: Books } },
            "the field `books` gives `flatten` and `empty`, and a flattened field takes the columns of its type and no other key",
        ),
    ];
    for (input, expected) in cases {
        assert_eq!(refusal(input), expected);
    }
}
