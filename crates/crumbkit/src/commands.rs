//! The branch export: `<tool> commands list [PATH]...`, which lists one
//! branch of a tool's command tree with each command's arguments, examples
//! and columns, so an agent loads a subtree in one call instead of reading
//! its help page by page (ADR-0026).
//!
//! The tool owns the command. It adds a `commands` resource with a `list`
//! subcommand that takes [`CommandsList`] to its own clap types, and its
//! handler passes the result of [`list`] to [`finish`](crate::finish) with
//! the document [`COMMANDS_LIST`]. A tool that does not want the command leaves
//! it out.
//!
//! ```
//! use std::process::ExitCode;
//!
//! use clap::{Parser, Subcommand};
//! use crumbkit::commands::{self, CommandsList};
//! use crumbkit::Tool;
//! use crumbkit::{NoInput, ViewFlags};
//!
//! /// Browse a small catalogue.
//! #[derive(Parser)]
//! #[command(name = "shelf")]
//! struct Cli {
//!     #[command(subcommand)]
//!     resource: Resource,
//!     #[command(flatten)]
//!     view: ViewFlags,
//!     #[command(flatten)]
//!     no_input: NoInput,
//! }
//!
//! #[derive(Subcommand)]
//! enum Resource {
//!     /// Explore shelf's commands.
//!     Commands {
//!         #[command(subcommand)]
//!         command: CommandsCommand,
//!     },
//! }
//!
//! #[derive(Subcommand)]
//! enum CommandsCommand {
//!     /// List one branch of shelf's commands with their arguments.
//!     List(CommandsList),
//! }
//!
//! const TOOL: Tool = Tool::new();
//!
//! fn run(args: &[&str]) -> ExitCode {
//!     let parsed = crumbkit::parse_from::<Cli>(&TOOL, args);
//!     let (cli, mut run) = match parsed {
//!         Ok(parsed) => parsed,
//!         Err(stop) => return stop.exit_code(),
//!     };
//!     match cli.resource {
//!         Resource::Commands { command: CommandsCommand::List(args) } => {
//!             // `list` builds the command tree in `run`, so it runs
//!             // before `finish`.
//!             let result = commands::list(&mut run, &TOOL, &args);
//!             crumbkit::finish(run, commands::COMMANDS_LIST, result)
//!         }
//!     }
//! }
//!
//! assert_eq!(run(&["shelf", "commands", "list"]), ExitCode::SUCCESS);
//! ```

mod groups;
mod row;

use std::borrow::Cow;
use std::fmt;

use clap::{Args, Command};
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::Serialize;
use serde::ser::{SerializeMap, Serializer};
use serde_json::Value;

pub use self::row::CommandRow;
use crate::help::exit;
use crate::{
    Call, Code, Document, Error, Failure, Listing, Page, Recovery, Run, Tool, codes, page,
};

#[cfg(test)]
mod tests;

/// The document that `commands list` prints: one page of the rows of a
/// branch and the number of visible commands in it. Its schema is
/// `crates/crumbkit/schemas/commands-list-v1.json`, which
/// [`schemas::document_schema`](crate::schemas::document_schema) builds.
pub const COMMANDS_LIST: Document<Listing<CommandRow>> = Document::new(
    "crumbkit",
    "commands-list",
    1,
    "One branch of the tool's commands with their arguments, examples and columns.",
)
.built_in();

/// The path from the root to `commands list`, which the recovery of a
/// `PATH` that names no visible command runs.
const LIST_PATH: &[&str] = &["commands", "list"];

/// The help text of `PATH`, which the schema also uses as its description.
const PATH_HELP: &str =
    "The names of the commands below the root that lead to the branch, such as `books list`";

/// The arguments of `<tool> commands list`: the names of the commands that
/// lead from the root to the branch, and the paging flags.
///
/// A tool's `commands list` subcommand takes it as its arguments type, as
/// in the [module example](self).
#[derive(Args, Clone, Debug, PartialEq, Eq)]
// The doc comment is rustdoc, and clap would copy it into the help of a
// command without a description of its own.
#[command(about = None, long_about = None)]
pub struct CommandsList {
    #[arg(value_name = "PATH", help = PATH_HELP)]
    path: Vec<String>,

    /// How many commands to print.
    #[command(flatten)]
    page: Page,
}

impl CommandsList {
    /// Returns the words of `PATH` as the caller typed them, so a tool that
    /// checks the path itself can read it.
    #[must_use]
    pub fn path(&self) -> &[String] {
        &self.path
    }
}

/// Serializes the arguments as an object with `path` beside the page's
/// `limit` and `all`, such as `{"path":["books"],"limit":25,"all":false}`,
/// as `#[serde(flatten)]` would.
///
/// This impl is written by hand so crumbkit needs no `serde_derive`.
impl Serialize for CommandsList {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(3))?;
        map.serialize_entry("path", &self.path)?;
        self.page.serialize_fields(&mut map)?;
        map.end()
    }
}

/// Describes the object that `Serialize` writes: the properties of `Page`'s
/// schema with `path` added.
///
/// This impl is written by hand so crumbkit needs no schemars `derive`
/// feature.
impl JsonSchema for CommandsList {
    fn schema_name() -> Cow<'static, str> {
        "CommandsList".into()
    }

    fn schema_id() -> Cow<'static, str> {
        "crumbkit::commands::CommandsList".into()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        let mut schema = <Page as JsonSchema>::json_schema(generator);
        let path = json_schema!({
            "description": PATH_HELP,
            "type": "array",
            "items": { "type": "string" },
        });
        if let Some(properties) = schema.get_mut("properties").and_then(Value::as_object_mut) {
            properties.insert("path".to_owned(), path.to_value());
        }
        if let Some(required) = schema.get_mut("required").and_then(Value::as_array_mut) {
            required.insert(0, Value::from("path"));
        }
        schema
    }
}

/// Returns the rows of the branch that `args` names in the command tree
/// that `run` holds, one page of them as
/// `args` asks, for the tool to pass to [`finish`](crate::finish) with
/// [`COMMANDS_LIST`].
///
/// The branch is the command that the words of `args` name below the root,
/// or the root when there are none, and then every visible command below it
/// in depth-first order. A hidden command and everything below it are left
/// out, as help leaves them out. Each row holds the command's path from the
/// tool's name, its about texts, its arguments, the examples and columns of
/// the leaf in `tool` whose path names it, and the goal headings of the
/// group in `tool` whose path names it.
///
/// A global argument is listed once: on the command that defines it, or on
/// the branch's first row when a command above the branch defines it, so a
/// branch such as `shelf commands list books` shows `--json`.
///
/// The tree that [`parse`](crate::parse) returns has no `help`
/// subcommands. A tool that builds its tree with plain clap and keeps
/// clap's generated `help` subcommands sees them listed as commands.
///
/// It builds the whole command tree through [`Run::command`], so the
/// rows show each command's inherited global arguments, argument groups and
/// numbers of values. The rest of the work grows with the size of the
/// branch, and happens only when the caller runs `commands list`. It builds rows for the page only, and
/// builds a row type's JSON Schema once for each leaf with a document on
/// the page.
///
/// # Errors
///
/// Returns a failure with the code `<tool>::commands::not_found` when a
/// word of `args` names no visible command. Its message names the visible
/// commands that the words before it reached, such as ``a word of PATH
/// names no visible command below `shelf books` ``, and never repeats a
/// word that the caller typed. Its recovery runs
/// `commands list` with the longest start of the words that names a
/// visible command, such as `shelf commands list books`, below the tool's
/// [help root](crate::help::Help::root) when `commands list` is visible
/// there, such as `cargo crumbkit commands list`. Otherwise it is rendered
/// against the tool's command, so it has no next step when the tool hides
/// or lacks `commands list`.
pub fn list(run: &mut Run, tool: &Tool, args: &CommandsList) -> Result<Listing<CommandRow>, Error> {
    let plain = page::default_text(run);
    let grouped = groups::wanted(run, args)
        .then(|| page::every_one(run.command_tree().get_name(), run.words()));
    let root = run.command();
    let mut node = root;
    let mut path = Vec::new();
    for word in &args.path {
        match node.find_subcommand(word) {
            Some(subcommand) if !subcommand.is_hide_set() => {
                node = subcommand;
                path.push(subcommand.get_name());
            }
            _ => {
                let prefix: Vec<String> = path.iter().map(|&name| name.to_owned()).collect();
                let recovery = match tool.get_help().below_root(root, LIST_PATH) {
                    Some(mut words) => {
                        words.extend(prefix.iter().cloned());
                        Call::typed(words)
                    }
                    None => prefix.iter().fold(Call::new(LIST_PATH), |call, name| {
                        call.value("path", name.clone())
                    }),
                };
                let tool = root.get_name().to_owned();
                return Err(CommandsError::NotFound {
                    tool,
                    prefix,
                    recovery,
                }
                .into());
            }
        }
    }
    // The branch's first row has no parent, so it lists the global
    // arguments that it inherits from the commands above the branch.
    let mut visits = Vec::new();
    visit(node, None, path, tool, &mut visits);
    let total = visits.len();
    let shown = args.page.limit().unwrap_or(total);
    let rows = visits
        .iter()
        .take(shown)
        .map(|visit| {
            CommandRow::new(
                root.get_name(),
                &visit.path,
                visit.command,
                visit.parent,
                tool,
                visit.built_in,
            )
        })
        .collect();
    let listing = Listing::new(rows, total).described("commands");
    Ok(match grouped {
        Some(every) => listing.in_place(groups::table(groups::base(root, tool), total, &every)),
        None if plain => listing,
        None => listing.note(exit::note(&tool.get_help().invocation(root), tool)),
    })
}

/// One visible command of the branch, with what its row needs to know.
struct Visit<'a> {
    /// The command.
    command: &'a Command,
    /// The command above it, or `None` for the branch's first command.
    parent: Option<&'a Command>,
    /// The real names of the subcommands from the root to the command.
    path: Vec<&'a str>,
    /// Whether crumbkit or one of its add-on crates provides the command.
    built_in: bool,
}

/// Adds `command`, at `path` below `parent`, to `visits`, and then each
/// visible command below it in depth-first order, leaving out a hidden
/// command and everything below it. It returns whether `command` is built
/// in, which it records on the command's visit.
///
/// A command without visible subcommands is built in when its leaf in
/// `tool` declares a document that crumbkit marks, as
/// [`row::built_in`] decides. A command with visible subcommands is built
/// in when every one of them is, so the mark comes from the same walk and
/// costs no second pass over the branch.
fn visit<'a>(
    command: &'a Command,
    parent: Option<&'a Command>,
    path: Vec<&'a str>,
    tool: &Tool,
    visits: &mut Vec<Visit<'a>>,
) -> bool {
    let below = path.clone();
    let index = visits.len();
    visits.push(Visit {
        command,
        parent,
        path,
        built_in: false,
    });
    let mut visible = 0_usize;
    let mut all_built_in = true;
    for subcommand in command.get_subcommands() {
        if subcommand.is_hide_set() {
            continue;
        }
        let mut path = below.clone();
        path.push(subcommand.get_name());
        visible += 1;
        all_built_in &= visit(subcommand, Some(command), path, tool, visits);
    }
    let built_in = if visible == 0 {
        row::built_in(&below, tool)
    } else {
        all_built_in
    };
    if let Some(visit) = visits.get_mut(index) {
        visit.built_in = built_in;
    }
    built_in
}

/// A failure of `commands list`.
#[derive(Debug)]
enum CommandsError {
    /// A word of `PATH` names no visible command.
    NotFound {
        /// The name of the root command, such as `shelf`.
        tool: String,
        /// The real names of the visible commands that the words before it
        /// name.
        prefix: Vec<String>,
        /// The call of `commands list` with `prefix`, below the tool's help
        /// root when it has one.
        recovery: Call,
    },
}

/// Prints the message, such as ``a word of PATH names no visible command
/// below `shelf books` ``. It names only the tool and the real names of the
/// visible commands before the word, so it never repeats a word that the
/// caller typed and never names a command that the tool hid.
impl fmt::Display for CommandsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound { tool, prefix, .. } => {
                write!(f, "a word of PATH names no visible command below `{tool}")?;
                for name in prefix {
                    write!(f, " {name}")?;
                }
                f.write_str("`")
            }
        }
    }
}

impl std::error::Error for CommandsError {}

impl Failure for CommandsError {
    fn code(&self) -> Code<'_> {
        match self {
            Self::NotFound { .. } => codes::COMMANDS_NOT_FOUND,
        }
    }

    fn recovery(&self) -> Recovery {
        match self {
            Self::NotFound { recovery, .. } => Recovery::Run(recovery.clone()),
        }
    }
}
