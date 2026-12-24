use super::quote;

#[test]
fn a_word_that_a_shell_would_split_or_expand_is_single_quoted() {
    assert_eq!(quote("--fields=title,year"), "--fields=title,year");
    assert_eq!(quote("./shelf.toml"), "./shelf.toml");
    assert_eq!(quote("Jane Austen"), "'Jane Austen'");
    assert_eq!(quote("$HOME"), "'$HOME'");
    assert_eq!(quote("*.txt"), "'*.txt'");
    assert_eq!(quote("~"), "'~'");
    assert_eq!(quote(""), "''");
    assert_eq!(quote("Ceres's"), r"'Ceres'\''s'");
}

#[test]
fn a_backslash_and_a_single_quote_stand_outside_the_quoted_parts() {
    assert_eq!(quote(r"C:\books"), r"'C:'\\'books'");
    assert_eq!(quote("'Emma'"), r"\''Emma'\'");
}

#[test]
fn an_equals_or_a_percent_sign_after_the_first_character_stays_bare() {
    assert_eq!(quote("title=Emma"), "title=Emma");
    assert_eq!(quote("50%"), "50%");
}

#[test]
fn a_backslash_before_a_quote_and_a_lone_backslash_stand_outside_the_quoted_parts() {
    assert_eq!(quote(r"a\'b"), r"'a'\\\''b'");
    assert_eq!(quote(r"\"), r"\\");
}

#[test]
fn a_word_that_starts_with_an_equals_or_a_percent_sign_is_single_quoted() {
    assert_eq!(quote("=ls"), "'=ls'");
    assert_eq!(quote("%self"), "'%self'");
}
