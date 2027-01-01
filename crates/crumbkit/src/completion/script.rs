//! The registration script that `completion print` prints.

use clap::Command;
use clap_complete::env::Shells;

use super::shell::Shell;

#[cfg(test)]
mod tests;

/// Returns the name that the person types to run the tool.
pub(crate) fn bin(command: &Command) -> &str {
    command.get_bin_name().unwrap_or(command.get_name())
}

/// Returns the registration script of `shell` for `command`, which sets the
/// completion variable `variable` and runs the tool by the name the person
/// types, so the shell finds it on `PATH`.
pub(crate) fn registration(
    shell: Shell,
    variable: &str,
    command: &Command,
) -> std::io::Result<String> {
    let shells = Shells::builtins();
    let completer = shells
        .completer(shell.name())
        .ok_or_else(|| std::io::Error::other("clap_complete does not know the shell"))?;
    let bin = bin(command);
    let mut script = Vec::new();
    completer.write_registration(variable, command.get_name(), bin, bin, &mut script)?;
    Ok(String::from_utf8_lossy(&script).into_owned())
}
