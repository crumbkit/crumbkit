//! End-to-end tests of shelf's `completion print` command.
#![cfg_attr(test, allow(clippy::disallowed_methods, reason = "BASE-5: test code"))]

use std::path::Path;

use snapbox::cmd::{Command, OutputAssert};

fn shelf(home: &Path, shell: Option<&str>, args: &[&str]) -> OutputAssert {
    let mut command = Command::new(env!("CARGO_BIN_EXE_shelf"))
        .args(args)
        .env_clear()
        .env("HOME", home)
        .env("XDG_STATE_HOME", home.join("state"));
    if let Some(shell) = shell {
        command = command.env("SHELL", shell);
    }
    command.assert()
}

fn stdout(output: &OutputAssert) -> String {
    String::from_utf8_lossy(&output.get_output().stdout).into_owned()
}

#[test]
fn print_without_shell_fails_with_the_unset_code_and_with_shell_prints_the_script() {
    let home = tempfile::tempdir().unwrap();

    let refused = shelf(home.path(), None, &["completion", "print", "--json"]).code(1);
    let twin = shelf(
        home.path(),
        None,
        &["completion", "print", "--json", "--shell", "fish"],
    )
    .success();

    assert!(
        stdout(&refused).contains("shelf::shell::unset"),
        "{}",
        stdout(&refused)
    );
    assert!(
        stdout(&twin).contains("COMPLETE=fish shelf"),
        "{}",
        stdout(&twin)
    );
}
