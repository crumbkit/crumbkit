use super::{MAX_CHARS, parse};
use crate::example::Field;
use crate::{ErrorCode, Query, QueryError, Span, Term};

fn errors(text: &str) -> Vec<QueryError> {
    parse::<Field>(text).unwrap_err()
}

fn message(text: &str) -> String {
    errors(text).first().unwrap().message.clone()
}

#[test]
fn a_mistyped_filter_name_suggests_the_filter_it_is_closest_to() {
    assert_eq!(
        message("form:erin"),
        "There is no filter called form; did you mean from?"
    );
    assert_eq!(
        message("tpye:html"),
        "There is no filter called tpye; did you mean type?"
    );
}

#[test]
fn a_filter_name_far_from_every_filter_names_the_filters_there_are() {
    assert_eq!(
        message("colour:red"),
        "There is no filter called colour; use type: or from:, or put the text in quotes to search for it."
    );
}

#[test]
fn a_filter_of_a_later_increment_names_the_filters_this_version_has() {
    assert_eq!(
        message("updated:7d"),
        "There is no filter called updated yet; use type: or from:, or put the text in quotes to search for it."
    );
}

#[test]
fn an_unclosed_quote_says_to_close_it() {
    assert_eq!(
        message("\"budget review"),
        "This quote is not closed; add \" after the last word of the phrase."
    );
}

#[test]
fn an_empty_value_uses_the_tool_s_hint_or_names_the_filter() {
    assert_eq!(
        message("type:"),
        "type needs a kind of share, such as type:markdown."
    );
    assert_eq!(
        message("from:"),
        "from needs a value after its colon; add one, or remove the filter."
    );
}

#[test]
fn a_query_of_the_most_characters_parses_and_one_more_is_too_long() {
    let longest = "a".repeat(MAX_CHARS);
    assert!(parse::<Field>(&longest).is_ok());
    let errors = errors(&format!("{longest}b"));
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].code, ErrorCode::TooLong);
    assert_eq!(errors[0].span, Span::new(MAX_CHARS, MAX_CHARS + 1));
}

#[test]
fn an_unknown_field_with_a_quoted_value_gives_one_error_and_no_stray_quote() {
    let errors = errors("foo:\"a b\" budget");
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0].code, ErrorCode::UnknownField);
    assert_eq!(errors[0].span, Span::new(0, 3));
}

#[test]
fn a_tab_or_a_newline_separates_parts_as_a_space_does() {
    let query: Query<Field> = parse("budget\treview\nFROM:me").unwrap();
    assert_eq!(query.parts().len(), 3);
    assert_eq!(query.to_string(), "budget review from:me");
    let Term::Filter { field, .. } = &query.parts()[2].term else {
        panic!("{query:?}");
    };
    assert_eq!(*field, Field::From);
}

#[test]
fn every_error_of_a_text_comes_back_in_the_order_of_the_text() {
    let codes: Vec<ErrorCode> = errors("\"\" - type:").iter().map(|e| e.code).collect();
    assert_eq!(
        codes,
        [
            ErrorCode::EmptyPhrase,
            ErrorCode::NothingToExclude,
            ErrorCode::EmptyValue
        ]
    );
}
