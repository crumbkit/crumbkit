use super::{Program, Step, StepCommand};
use crate::Call;

/// A program that the tests name in their steps.
const GIT: Program = Program::new("git");

#[test]
fn a_step_holds_its_sentence_and_its_commands_in_the_order_they_were_added() {
    let step = Step::new("Commit the change.")
        .run(GIT, ["commit", "-m", "Add books"])
        .call(Call::new(&["books", "list"]));

    assert_eq!(step.sentence, "Commit the change.");
    assert_eq!(
        step.commands,
        [
            StepCommand::Program {
                program: GIT,
                args: vec!["commit".to_owned(), "-m".to_owned(), "Add books".to_owned()],
            },
            StepCommand::Call(Call::new(&["books", "list"])),
        ]
    );
}

#[test]
fn a_program_command_renders_its_name_and_quotes_each_argument_for_a_shell() {
    let args = [
        "use".to_owned(),
        "ruby@3.4".to_owned(),
        "it's".to_owned(),
        String::new(),
    ];

    let line = super::program_line(Program::new("mise"), &args);

    assert_eq!(line.as_deref(), Some(r"mise use ruby@3.4 'it'\''s' ''"));
}

#[test]
fn a_program_command_with_a_control_format_or_separator_character_in_an_argument_renders_nothing() {
    for arg in [
        "a\nb",
        "\u{1b}[31m",
        "\u{202e}txt",
        "a\u{2028}b",
        "a\u{2029}b",
    ] {
        let line = super::program_line(GIT, &["commit".to_owned(), arg.to_owned()]);

        assert_eq!(line, None, "{arg:?}");
    }
}
