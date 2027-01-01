//! Fast, zero-ceremony convention checks for `shelf`.

use clap::CommandFactory as _;
use shelf::{Cli, TOOL};

#[test]
fn cli_conventions_hold() {
    crumbkit_test::check_cli(&Cli::command(), &TOOL);
}

#[test]
fn embedded_skill_commands_parse() {
    crumbkit_test::check_skill(&Cli::command(), include_str!("../skill/SKILL.md"));
}
