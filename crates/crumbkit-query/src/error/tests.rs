use crate::error::listed;
use crate::example::Field;
use crate::{ErrorCode, Fields, QueryError, Span};

#[test]
fn an_error_code_is_spelled_without_any_tool_s_prefix() {
    assert_eq!(ErrorCode::UnknownField.text(), "unknown_field");
    assert_eq!(ErrorCode::UnclosedQuote.text(), "unclosed_quote");
    assert_eq!(ErrorCode::EmptyValue.text(), "empty_value");
    assert_eq!(ErrorCode::EmptyPhrase.text(), "empty_phrase");
    assert_eq!(ErrorCode::NothingToExclude.text(), "nothing_to_exclude");
    assert_eq!(ErrorCode::TooLong.text(), "too_long");
}

#[test]
fn a_tool_s_own_code_is_spelled_as_the_tool_gives_it() {
    const UNKNOWN_PERSON: ErrorCode = ErrorCode::Tool("unknown_person");
    assert_eq!(UNKNOWN_PERSON.text(), "unknown_person");
    assert_eq!(UNKNOWN_PERSON, ErrorCode::Tool("unknown_person"));
    assert_ne!(UNKNOWN_PERSON, ErrorCode::UnknownField);
}

#[test]
fn an_error_code_writes_its_spelling_as_json() {
    let json =
        serde_json::to_string(&[ErrorCode::EmptyValue, ErrorCode::Tool("unknown_type")]).unwrap();
    assert_eq!(json, r#"["empty_value","unknown_type"]"#);
}

#[test]
fn an_error_prints_its_sentence() {
    let error = QueryError::new(ErrorCode::TooLong, Span::new(3, 4), "Remove the text.");
    assert_eq!(error.to_string(), "Remove the text.");
    let source: &dyn std::error::Error = &error;
    assert!(source.source().is_none());
}

#[test]
fn the_filters_an_unknown_filter_lists_join_with_commas_and_a_last_or() {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    enum Three {
        Type,
        From,
        Path,
    }
    impl Fields for Three {
        const ALL: &'static [Self] = &[Self::Type, Self::From, Self::Path];
        fn name(self) -> &'static str {
            match self {
                Self::Type => "type",
                Self::From => "from",
                Self::Path => "path",
            }
        }
    }
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    struct One;
    impl Fields for One {
        const ALL: &'static [Self] = &[Self];
        fn name(self) -> &'static str {
            "type"
        }
    }
    assert_eq!(listed::<Three>(), "type:, from: or path:");
    assert_eq!(listed::<Field>(), "type: or from:");
    assert_eq!(listed::<One>(), "type:");
}
