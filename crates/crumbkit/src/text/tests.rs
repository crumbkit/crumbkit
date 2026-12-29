use super::{hex, line_of};

#[test]
fn hex_writes_two_lowercase_digits_per_byte() {
    assert_eq!(hex(&[0x00, 0x0f, 0xa0, 0xff, 0x12]), "000fa0ff12");
}

#[test]
fn hex_of_no_bytes_is_empty() {
    assert_eq!(hex(&[]), "");
}

#[test]
fn line_of_counts_lines_from_one() {
    let text = "a = 1\nb = 2\nc = 3\n";

    assert_eq!(line_of(text, 0), 1);
    assert_eq!(line_of(text, 5), 1);
    assert_eq!(line_of(text, 6), 2);
    assert_eq!(line_of(text, 12), 3);
}

#[test]
fn line_of_an_offset_past_the_end_is_the_line_after_the_last_newline() {
    assert_eq!(line_of("a\nb\n", 100), 3);
}

#[test]
fn line_of_an_offset_inside_a_character_counts_the_newlines_before_it() {
    // "é" is two bytes, so offset 3 falls inside it.
    assert_eq!(line_of("a\né", 3), 2);
}

#[cfg(feature = "toml")]
mod toml_problems {
    use super::super::{TomlProblem, problem_at, toml_problem};

    fn problem(text: &str) -> TomlProblem {
        let error = toml::de::DeTable::parse(text).unwrap_err();
        toml_problem(text, &error)
    }

    #[test]
    fn a_problem_gives_its_line_and_column_from_one() {
        let found = problem("a = 1\nb = = 2\n");

        assert_eq!(found.line, Some(2));
        assert_eq!(found.column, Some(5));
    }

    #[test]
    fn a_problem_message_is_one_line() {
        let found = problem("a = 1\nb = = 2\n");

        assert_ne!(found.message, "");
        assert!(!found.message.contains('\n'), "{}", found.message);
        assert!(!found.message.contains("  "), "{}", found.message);
    }

    #[test]
    fn a_problem_displays_its_message_and_position_in_one_line() {
        let found = problem("a = 1\nb = = 2\n");

        assert_eq!(
            found.to_string(),
            format!("{} at line 2 column 5", found.message)
        );
    }

    #[test]
    fn a_column_counts_characters_and_not_bytes() {
        let found = problem("\"é\" = = 1\n");

        assert_eq!(found.line, Some(1));
        assert_eq!(found.column, Some(7));
    }

    #[test]
    fn a_problem_without_a_position_displays_its_message_alone() {
        let found = problem_at("", "no table  here\n", None);

        assert_eq!(found.line, None);
        assert_eq!(found.column, None);
        assert_eq!(found.to_string(), "no table here");
    }
}
