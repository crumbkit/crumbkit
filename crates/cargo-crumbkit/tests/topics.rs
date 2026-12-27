//! End-to-end tests of the help topics: each command line that names a
//! topic runs, as a caller types it, through the built binary.
#![cfg_attr(test, allow(clippy::disallowed_methods, reason = "BASE-5: test code"))]

mod support;

/// Runs `line`, a command line that starts with `cargo crumbkit`, as cargo
/// runs it: cargo finds the binary `cargo-crumbkit` and passes it every
/// word after `cargo`. The run gets a null standard input, a cleared
/// environment and a fresh home, as [`support::run`] starts it. Returns
/// the run's standard output followed by its standard error, as a terminal
/// shows them, after checking that the run succeeded, or the error message
/// of a binary that cannot start. The notes of a text result, such as
/// `commands list`'s exit-code note, are on standard error.
fn run_as_cargo_does(line: &str) -> Result<String, String> {
    let words: Vec<&str> = line.split(' ').collect();
    assert_eq!(words.get(..2), Some(&["cargo", "crumbkit"][..]), "{line}");
    let output = support::run(&words[2..])?;
    assert!(output.status.success(), "{line}: {output:?}");
    let mut text = String::from_utf8(output.stdout).map_err(|error| format!("{line}: {error}"))?;
    text.push_str(std::str::from_utf8(&output.stderr).map_err(|error| format!("{line}: {error}"))?);
    Ok(text)
}

/// Returns the command in the first pair of backticks of the line of
/// `text` that starts with `start`, or `None` when no line has one.
fn quoted(text: &str, start: &str) -> Option<String> {
    let line = text.lines().find(|line| line.starts_with(start))?;
    line.split('`').nth(1).map(str::to_owned)
}

#[test]
fn the_topics_line_of_cargo_crumbkit_s_help_names_a_command_that_prints_the_topic() {
    let help = run_as_cargo_does("cargo crumbkit -h").unwrap();
    let line = quoted(&help, "Topics:")
        .unwrap()
        .replace("<TOPIC>", "exit-codes");

    assert_eq!(line, "cargo crumbkit help exit-codes");
    assert!(
        run_as_cargo_does(&line)
            .unwrap()
            .starts_with("Exit codes\n")
    );
}

#[test]
fn the_exit_code_note_of_commands_list_names_a_command_that_prints_the_topic() {
    let list = run_as_cargo_does("cargo crumbkit commands list --all").unwrap();
    let line = quoted(&list, "Exit codes:").unwrap();

    assert_eq!(line, "cargo crumbkit help exit-codes");
    assert!(
        run_as_cargo_does(&line)
            .unwrap()
            .starts_with("Exit codes\n")
    );
}

#[test]
fn help_without_a_topic_prints_the_long_help_whose_topics_line_names_a_command_that_prints_one() {
    let help = run_as_cargo_does("cargo crumbkit help").unwrap();
    let line = quoted(&help, "Topics:")
        .unwrap()
        .replace("<TOPIC>", "exit-codes");

    assert_eq!(Ok(help), run_as_cargo_does("cargo crumbkit --help"));
    assert_eq!(line, "cargo crumbkit help exit-codes");
}
