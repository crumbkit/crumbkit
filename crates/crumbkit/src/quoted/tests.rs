//! Tests for quoted input: which text and paths print, what they print in
//! their place, their JSON form and their schema.

use std::path::{Path, PathBuf};

use proptest::prelude::*;
use schemars::{JsonSchema, SchemaGenerator};
use serde_json::{Value, json};

use super::{Quoted, QuotedPath};
use crate::{Field, FieldValue};

/// Text that looks like a secret or is too long or mixed to be a name. None
/// of these values is a real credential.
const WITHHELD: [&str; 15] = [
    "",
    "op://vault/item/field",
    "op://Vault/Item/FAKESECRET1",
    "op:FAKESECRET2",
    "https://u:s3cret@host/x",
    "https://u:FAKEPASS3@h.example.com",
    "u:FAKEPASS4@host",
    "ghp_FAKEtoken0123456789abcdefABCDEF0123",
    "sk-FAKEtoken0123456789abcdef0123456789",
    "tok_FAKESECRETabcdefABCDEF0123456789abcd",
    "GHP_FAKEUNITNAME5abc",
    "Hunter2Secret",
    "a b",
    "a/b",
    "fakesecret0123456789abcdef0123456789abcdef",
];

/// Names in one case of at most 32 bytes.
const NAMES: [&str; 5] = ["api-server", "postgres.16", "RUST_LOG", "a", "x_1"];

/// Returns the JSON form of `value`.
fn json_of(value: &impl serde::Serialize) -> Value {
    serde_json::to_value(value).expect("a quoted value serializes")
}

#[test]
fn a_name_in_one_case_of_at_most_32_bytes_prints_in_backticks() {
    let longest = "b".repeat(32);
    for name in NAMES.into_iter().chain([longest.as_str()]) {
        let quoted = Quoted::new(name);
        assert!(quoted.is_quotable(), "{name}");
        assert_eq!(quoted.to_string(), format!("`{name}`"));
    }
}

#[test]
fn a_reference_a_url_a_token_or_a_long_name_prints_not_quoted() {
    let longer = "b".repeat(33);
    for text in WITHHELD.into_iter().chain([longer.as_str()]) {
        let quoted = Quoted::new(text);
        assert!(!quoted.is_quotable(), "{text}");
        assert_eq!(quoted.to_string(), "(not quoted)", "{text}");
    }
}

#[test]
fn text_with_a_newline_or_an_escape_character_prints_not_quoted() {
    for text in [
        "api\nserver",
        "api\u{1b}[31m",
        "api\tserver",
        "api\r",
        "\u{0}",
    ] {
        assert_eq!(Quoted::new(text).to_string(), "(not quoted)", "{text:?}");
    }
}

#[test]
fn a_name_serializes_as_a_string() {
    for name in NAMES {
        assert_eq!(json_of(&Quoted::new(name)), json!(name));
    }
}

#[test]
fn withheld_text_serializes_as_null() {
    for text in WITHHELD {
        assert_eq!(json_of(&Quoted::new(text)), Value::Null, "{text}");
    }
}

#[test]
fn debug_prints_what_display_prints() {
    for text in NAMES.into_iter().chain(WITHHELD) {
        let quoted = Quoted::new(text);
        assert_eq!(format!("{quoted:?}"), quoted.to_string());
    }
    assert_eq!(
        format!("{:?}", Quoted::new("op://vault/item/field")),
        "(not quoted)"
    );
}

#[test]
fn a_failure_field_holds_a_name_and_holds_null_for_withheld_text() {
    let name = Field::shown("process", &Quoted::new("api-server"));
    assert_eq!(name.value(), &FieldValue::from("api-server"));
    let secret = Field::shown("process", &Quoted::new("op://vault/item/field"));
    assert_eq!(secret.value(), &FieldValue::Null);
}

#[test]
fn the_schema_is_a_string_or_null() {
    let schema = Quoted::json_schema(&mut SchemaGenerator::default());
    assert_eq!(schema.get("type"), Some(&json!(["string", "null"])));
    let schema = QuotedPath::json_schema(&mut SchemaGenerator::default());
    assert_eq!(schema.get("type"), Some(&json!(["string", "null"])));
}

#[test]
fn a_path_prints_only_when_each_of_its_names_is_name_shaped() {
    for path in ["cli/starmap.toml", "/data", "./web/", "../api"] {
        let quoted = QuotedPath::new(Path::new(path));
        assert!(quoted.is_quotable(), "{path}");
        assert_eq!(quoted.to_string(), format!("`{path}`"), "{path}");
        assert_eq!(json_of(&quoted), json!(path), "{path}");
    }
}

#[test]
fn a_path_with_a_reference_an_at_sign_or_a_long_name_prints_not_quoted() {
    let long_name = format!("data/{}", "b".repeat(33));
    for path in [
        "",
        "op:/Vault/FAKESTAR6",
        "https:/u:FAKEPASS100@h/starmap.toml",
        "/u:FAKEPASS80@h/x",
        "data/user@host",
        "target/**",
        long_name.as_str(),
    ] {
        let quoted = QuotedPath::new(Path::new(path));
        assert!(!quoted.is_quotable(), "{path}");
        assert_eq!(quoted.to_string(), "(not quoted)", "{path}");
        assert_eq!(format!("{quoted:?}"), "(not quoted)", "{path}");
        assert_eq!(json_of(&quoted), Value::Null, "{path}");
    }
}

#[test]
fn a_path_of_at_most_104_bytes_prints_and_a_longer_one_does_not() {
    // Three names of 25 bytes, a last name of 26 bytes and three slashes
    // make 104 bytes, and one more byte in the last name makes 105. Each
    // name is name-shaped on its own.
    let name = "a".repeat(25);
    let last = "a".repeat(21);
    let at_most: PathBuf = [name.as_str(), &name, &name, &format!("{last}.toml")]
        .iter()
        .collect();
    assert_eq!(at_most.as_os_str().len(), 104);
    assert_eq!(
        QuotedPath::new(&at_most).to_string(),
        format!("`{}`", at_most.display())
    );
    let longer: PathBuf = [name.as_str(), &name, &name, &format!("{last}a.toml")]
        .iter()
        .collect();
    assert_eq!(longer.as_os_str().len(), 105);
    assert!(!QuotedPath::new(&longer).is_quotable());
    assert_eq!(QuotedPath::new(&longer).to_string(), "(not quoted)");
}

#[test]
fn lowercase_text_with_one_forbidden_character_prints_not_quoted() {
    for forbidden in [':', '@', '/', '?', '#', ' ', '`'] {
        let text = format!("user{forbidden}hunter2");
        let quoted = Quoted::new(&text);
        assert!(!quoted.is_quotable(), "{text}");
        assert_eq!(quoted.to_string(), "(not quoted)", "{text}");
        assert_eq!(json_of(&quoted), Value::Null, "{text}");
    }
}

#[test]
fn lowercase_text_with_a_dash_an_underscore_or_a_dot_in_the_same_place_prints() {
    for allowed in ['-', '_', '.'] {
        let text = format!("user{allowed}hunter2");
        let quoted = Quoted::new(&text);
        assert!(quoted.is_quotable(), "{text}");
        assert_eq!(quoted.to_string(), format!("`{text}`"));
        assert_eq!(json_of(&quoted), json!(text));
    }
}

#[test]
fn a_path_whose_names_are_each_name_shaped_prints_even_when_they_spell_a_token() {
    // The rule judges each name on its own, so a one-case token split into
    // names of at most 32 bytes prints, as the rustdoc says.
    let hex = "0123456789abcdef".repeat(2);
    let token = format!("{hex}/{hex}/{hex}");
    assert_eq!(
        QuotedPath::new(Path::new(&token)).to_string(),
        format!("`{token}`")
    );
    assert_eq!(
        QuotedPath::new(Path::new("ghp_/ABCD/efgh")).to_string(),
        "`ghp_/ABCD/efgh`"
    );
}

#[cfg(windows)]
#[test]
fn a_windows_path_with_a_prefix_prints_not_quoted() {
    for path in [r"C:\data", r"\\server\share\data"] {
        let quoted = QuotedPath::new(Path::new(path));
        assert!(!quoted.is_quotable(), "{path}");
        assert_eq!(quoted.to_string(), "(not quoted)", "{path}");
    }
}

#[cfg(windows)]
#[test]
fn a_windows_path_without_a_prefix_prints() {
    for path in [r"\data", r"cli\starmap.toml"] {
        let quoted = QuotedPath::new(Path::new(path));
        assert!(quoted.is_quotable(), "{path}");
        assert_eq!(quoted.to_string(), format!("`{path}`"));
    }
}

/// Returns whether `text` is name-shaped, written apart from the module's
/// rule so the property tests check the rule against a second statement.
fn name_shaped(text: &str) -> bool {
    let lower = text
        .chars()
        .all(|c| matches!(c, 'a'..='z' | '0'..='9' | '-' | '_' | '.'));
    let upper = text
        .chars()
        .all(|c| matches!(c, 'A'..='Z' | '0'..='9' | '_'));
    (1..=32).contains(&text.len()) && (lower || upper)
}

proptest! {
    #[test]
    fn quoted_text_prints_the_input_only_when_it_is_name_shaped(
        text in prop_oneof![".{0,40}", "[a-zA-Z0-9_.:/@ -]{0,40}", "[a-z0-9_.-]{0,40}"],
    ) {
        let quoted = Quoted::new(&text);
        prop_assert_eq!(quoted.is_quotable(), name_shaped(&text));
        let shown = quoted.to_string();
        if quoted.is_quotable() {
            prop_assert_eq!(&shown, &format!("`{text}`"));
            prop_assert_eq!(json_of(&quoted), json!(text));
        } else {
            prop_assert_eq!(shown.as_str(), "(not quoted)");
            prop_assert_eq!(json_of(&quoted), Value::Null);
        }
        prop_assert_eq!(format!("{quoted:?}"), shown);
    }

    #[test]
    fn lowercase_text_with_forbidden_characters_prints_only_when_it_is_name_shaped(
        text in "[a-z0-9_.:@/?#` -]{1,32}",
    ) {
        let quoted = Quoted::new(&text);
        prop_assert_eq!(quoted.is_quotable(), name_shaped(&text));
        if name_shaped(&text) {
            prop_assert_eq!(quoted.to_string(), format!("`{text}`"));
        } else {
            prop_assert_eq!(quoted.to_string(), "(not quoted)");
        }
    }

    #[test]
    fn a_quoted_path_prints_the_input_only_when_it_is_quotable(
        text in "[a-zA-Z0-9_.:@ /-]{0,120}",
    ) {
        let path = Path::new(&text);
        let quoted = QuotedPath::new(path);
        let shown = quoted.to_string();
        if quoted.is_quotable() {
            prop_assert!(text.len() <= 104);
            prop_assert_eq!(&shown, &format!("`{}`", path.display()));
        } else {
            prop_assert_eq!(shown.as_str(), "(not quoted)");
            prop_assert_eq!(json_of(&quoted), Value::Null);
        }
        prop_assert_eq!(format!("{quoted:?}"), shown);
    }
}
