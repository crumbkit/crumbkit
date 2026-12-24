//! Tests for the names of other programs.

use super::Program;

#[test]
fn a_program_name_may_hold_letters_digits_and_the_marks_dash_underscore_dot_and_plus() {
    let program = Program::new("g++-14.2_x");

    assert_eq!(program.name(), "g++-14.2_x");
}

#[test]
#[should_panic(expected = "a program name is one word")]
fn an_empty_program_name_panics() {
    let _ = Program::new("");
}

#[test]
#[should_panic(expected = "a program name is one word")]
fn a_program_name_with_a_space_panics_so_its_arguments_stay_separate() {
    let _ = Program::new("git commit");
}

#[test]
#[should_panic(expected = "a program name is one word")]
fn a_program_name_with_a_slash_panics_so_a_step_names_no_path() {
    let _ = Program::new("/usr/bin/git");
}

#[test]
#[should_panic(expected = "a program name is one word")]
fn a_program_name_that_starts_with_a_dash_panics_so_it_never_reads_as_a_flag() {
    let _ = Program::new("-git");
}
