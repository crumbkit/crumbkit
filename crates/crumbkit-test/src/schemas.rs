//! Schema filename and formatting helpers shared with `released`.

use clap::Command;
use serde::Serialize;

/// Directory under `tests/released` holding full-form frozen schemas.
pub(crate) const FULL_DIR: &str = "full";

/// Formats a command's path as a readable command line.
pub(crate) fn command_line(command: &Command, path: &[&str]) -> String {
    if path.is_empty() {
        command.get_name().to_owned()
    } else {
        format!("{} {}", command.get_name(), path.join(" "))
    }
}

/// Formats a serializable value as pretty-printed JSON with a trailing newline.
pub(crate) fn golden_text<T: Serialize>(value: &T) -> String {
    #[expect(
        clippy::expect_used,
        reason = "schemars JSON schemas and break files are always valid JSON"
    )]
    let mut text =
        serde_json::to_string_pretty(value).expect("crumbkit-test serializes JSON schema data");
    text.push('\n');
    text
}
