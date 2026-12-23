//! Tests for splitting a command line into words.

use super::split;

/// Returns the words of `line`, or panics with the reason it cannot be split.
fn words(line: &str) -> Vec<String> {
    split(line).unwrap()
}

#[test]
fn spaces_and_tabs_separate_words() {
    assert_eq!(
        words("shelf  books\tlist --limit 5"),
        ["shelf", "books", "list", "--limit", "5"]
    );
}

#[test]
fn quotes_and_backslashes_join_words_as_a_shell_does() {
    assert_eq!(
        words(r#"shelf books add 'Jane Austen' "Emma \"E\"" a\ b"#),
        ["shelf", "books", "add", "Jane Austen", r#"Emma "E""#, "a b"]
    );
    assert_eq!(words("shelf books add ''"), ["shelf", "books", "add", ""]);
}

#[test]
fn a_pipe_a_list_operator_or_a_comment_ends_the_command() {
    assert_eq!(words("shelf books list | head"), ["shelf", "books", "list"]);
    assert_eq!(words("shelf books list|head"), ["shelf", "books", "list"]);
    assert_eq!(
        words("shelf books list && shelf"),
        ["shelf", "books", "list"]
    );
    assert_eq!(words("shelf books list; ls"), ["shelf", "books", "list"]);
    assert_eq!(
        words("shelf books list # first page"),
        ["shelf", "books", "list"]
    );
    assert_eq!(
        words("shelf books show a#b"),
        ["shelf", "books", "show", "a#b"]
    );
}

#[test]
fn a_redirection_ends_the_command_with_its_file_descriptor() {
    assert_eq!(
        words("shelf books list > out.txt"),
        ["shelf", "books", "list"]
    );
    assert_eq!(
        words("shelf books list 2>/dev/null"),
        ["shelf", "books", "list"]
    );
    assert_eq!(
        words("shelf books list < in.txt"),
        ["shelf", "books", "list"]
    );
}

#[test]
fn an_angle_bracket_placeholder_stays_one_word() {
    assert_eq!(
        words("shelf books show <id> --from <file name>"),
        ["shelf", "books", "show", "<id>", "--from", "<file name>"]
    );
    assert_eq!(
        words("shelf books list --format=<FORMAT>"),
        ["shelf", "books", "list", "--format=<FORMAT>"]
    );
}

#[test]
fn an_unclosed_quote_gives_a_reason() {
    assert_eq!(
        split("shelf books add 'Jane").unwrap_err(),
        "the command line has an unclosed quote"
    );
}

#[test]
fn a_word_that_crumbkit_quotes_reads_back_as_it_was() {
    for word in [r"C:\books", "Ceres's", "a;b|c #d", ""] {
        let line = format!("shelf books add {} --all", crumbkit::help::quote(word));
        assert_eq!(
            words(&line),
            ["shelf", "books", "add", word, "--all"],
            "{line}"
        );
    }
}

#[test]
fn a_word_with_a_backslash_or_a_leading_sign_that_crumbkit_quotes_reads_back_as_it_was() {
    for word in [r"a\'b", r"\", "=ls", "%self"] {
        let line = format!("shelf books add {} --all", crumbkit::help::quote(word));
        assert_eq!(
            words(&line),
            ["shelf", "books", "add", word, "--all"],
            "{line}"
        );
    }
}

#[test]
fn a_newline_outside_quotes_ends_the_command_and_one_inside_quotes_is_kept() {
    assert_eq!(
        words("shelf books add \"Jane\nAusten\" --json\nshelf books list"),
        ["shelf", "books", "add", "Jane\nAusten", "--json"]
    );
    assert_eq!(
        words("shelf books add 'a\nb'\n--json"),
        ["shelf", "books", "add", "a\nb"]
    );
}
