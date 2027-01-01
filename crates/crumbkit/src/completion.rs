//! The completion command: `<tool> completion print`, which prints the
//! shell's dynamic completion registration script.
//!
//! The registration script is `clap_complete`'s dynamic registration, which
//! runs the tool for each Tab press, so [`complete`](crate::complete())
//! answers it from the tool's current commands. A person loads it from
//! their startup file, such as `source <(shelf completion print --shell zsh)`.
//!
//! ```
//! use std::process::ExitCode;
//!
//! use clap::{CommandFactory, Parser, Subcommand};
//! use crumbkit::Tool;
//! use crumbkit::completion::{self, COMPLETION_PRINT, CompletionPrint};
//! use crumbkit::help::{Help, Leaf};
//! use crumbkit::ViewFlags;
//!
//! /// Browse a small catalogue.
//! #[derive(Parser)]
//! #[command(name = "shelf")]
//! struct Cli {
//!     #[command(subcommand)]
//!     resource: Resource,
//!     #[command(flatten)]
//!     view: ViewFlags,
//! }
//!
//! #[derive(Subcommand)]
//! enum Resource {
//!     /// Set up shelf's shell completion.
//!     Completion {
//!         #[command(subcommand)]
//!         command: CompletionCommand,
//!     },
//! }
//!
//! #[derive(Subcommand)]
//! enum CompletionCommand {
//!     /// Print shelf's completion registration script.
//!     Print(CompletionPrint),
//! }
//!
//! const TOOL: Tool = Tool::new().help(Help::new().leaves(&[
//!     Leaf::new(&["completion", "print"]).document(COMPLETION_PRINT),
//! ]));
//!
//! fn run(args: &[&str]) -> ExitCode {
//!     let (cli, run) = match crumbkit::parse_from::<Cli>(&TOOL, args) {
//!         Ok(parsed) => parsed,
//!         Err(stop) => return stop.exit_code(),
//!     };
//!     let Resource::Completion { command } = cli.resource;
//!     match command {
//!         CompletionCommand::Print(args) => {
//!             let result = completion::print(Cli::command, &args);
//!             crumbkit::finish(run, COMPLETION_PRINT, result)
//!         }
//!     }
//! }
//!
//! assert_eq!(
//!     run(&["shelf", "completion", "print", "--shell", "fish"]),
//!     ExitCode::SUCCESS
//! );
//! ```

mod rows;
mod script;
mod shell;

use clap::{Args, Command};

pub use self::rows::Script;
use self::shell::{Shell, chosen};
use crate::{Document, Error, Prose};

/// The document that `completion print` prints: the shell's registration
/// script. Its schema is `crates/crumbkit/schemas/completion-print-v1.json`.
pub const COMPLETION_PRINT: Document<Prose<Script>> = Document::new(
    "crumbkit",
    "completion-print",
    1,
    "The shell's registration script for the tool's completion.",
)
.built_in();

/// The arguments of `<tool> completion print`: the shell.
#[derive(Args, Clone, Debug, Default, PartialEq, Eq)]
#[command(about = None, long_about = None)]
pub struct CompletionPrint {
    /// Print the script of this shell in place of the one that SHELL names
    #[arg(long, value_enum, value_name = "SHELL")]
    shell: Option<Shell>,
}

/// Returns the registration script of the shell, for the tool to pass to
/// [`finish`](crate::finish) with [`COMPLETION_PRINT`].
///
/// The script is the one that `COMPLETE=<shell> <tool>` prints, except that
/// it runs the tool by the name that the person types in place of the
/// binary's path. It serves bash, elvish, fish, PowerShell and zsh.
///
/// # Errors
///
/// Returns a failure with the code `<tool>::shell::unset` when no `--shell`
/// is given and `SHELL` is unset or empty, and `<tool>::shell::unknown`
/// when `SHELL` names a shell that completion does not serve.
pub fn print(
    command: impl FnOnce() -> Command,
    args: &CompletionPrint,
) -> Result<Prose<Script>, Error> {
    print_in(
        &command(),
        args.shell,
        std::env::var_os("SHELL").as_ref(),
        crate::complete::variable(),
    )
}

/// Returns the script that [`print`] prints, for the `SHELL` variable
/// `shell_var` and the completion variable `variable`.
fn print_in(
    command: &Command,
    shell: Option<Shell>,
    shell_var: Option<&std::ffi::OsString>,
    variable: &str,
) -> Result<Prose<Script>, Error> {
    let shell = chosen(shell, shell_var)?;
    let text = script::registration(shell, variable, command).map_err(Error::unclassified)?;
    Ok(Prose::new(Script { shell, text }))
}

#[cfg(test)]
mod tests;
