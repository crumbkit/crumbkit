//! Fast, zero-ceremony convention checks for `reading`.

use clap::CommandFactory as _;
use reading::{Cli, TOOL};

#[test]
fn cli_conventions_hold() {
    crumbkit_test::check_cli(&Cli::command(), &TOOL);
}
