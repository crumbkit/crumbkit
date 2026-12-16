use super::check_shell_words;
use crate::testing::panic_message;

#[test]
fn a_line_that_each_shell_reads_as_its_words_passes() {
    check_shell_words(&[
        (
            "shelf books add 'Jane Austen'",
            &["shelf", "books", "add", "Jane Austen"],
        ),
        (r"shelf 'Ceres'\''s' ''", &["shelf", "Ceres's", ""]),
    ]);
}

#[test]
fn a_line_that_sh_reads_as_other_words_names_sh_and_the_words_it_read() {
    let message = panic_message(|| {
        check_shell_words(&[("shelf Jane Austen", &["shelf", "Jane Austen"])]);
    })
    .unwrap();

    assert!(
        message.contains(r#"sh reads `shelf Jane Austen` as Ok(["shelf", "Jane", "Austen"])"#),
        "{message}"
    );
}

#[test]
fn a_line_that_bash_expands_with_history_on_names_that_bash() {
    let message = panic_message(|| {
        check_shell_words(&[(r#"shelf "a!b""#, &["shelf", "a!b"])]);
    })
    .unwrap();

    // sh and a bash without history expansion read the line as written.
    assert!(
        message.contains("bash with history expansion reads"),
        "{message}"
    );
    assert!(!message.contains("\nsh reads"), "{message}");
    assert!(!message.contains("\nbash reads"), "{message}");
}
