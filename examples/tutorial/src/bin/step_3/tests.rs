use clap::CommandFactory as _;

use super::{Cli, TOOL};

#[test]
fn cli_conventions_hold() {
    crumbkit_test::check_cli(&Cli::command(), &TOOL);
}
