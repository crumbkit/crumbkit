use clap::Command;

use super::registration;
use crate::completion::shell::Shell;

fn shelf() -> Command {
    Command::new("shelf").subcommand(Command::new("books"))
}

#[test]
fn the_registration_runs_the_tool_by_its_name_with_the_completion_variable() {
    let script = registration(Shell::Fish, "COMPLETE", &shelf()).unwrap();

    assert_eq!(
        script,
        "complete --keep-order --exclusive --command shelf --arguments \"(COMPLETE=fish shelf -- (commandline --current-process --tokenize --cut-at-cursor) (commandline --current-token))\"\n"
    );
}

#[test]
fn the_registration_sets_the_variable_that_the_tool_declared() {
    let script = registration(Shell::Bash, "SHELF_COMPLETE", &shelf()).unwrap();

    assert!(script.contains("SHELF_COMPLETE=\"bash\""), "{script}");
    assert!(script.contains("-F _clap_complete_shelf shelf"), "{script}");
}

#[test]
fn every_shell_has_a_registration() {
    for shell in [
        Shell::Bash,
        Shell::Elvish,
        Shell::Fish,
        Shell::Powershell,
        Shell::Zsh,
    ] {
        let script = registration(shell, "COMPLETE", &shelf()).unwrap();
        assert!(script.contains("shelf"), "{script}");
    }
}
