//! The reader of the `<tool>/commands-list/v1` document that a tool's
//! `commands list --all --json --full` prints. The schema of the document
//! is crumbkit's `crates/crumbkit/schemas/commands-list-v1.json`, which
//! describes each field.
//!
//! [`CommandsList::read`] reads the whole document once: it checks the
//! whole schema id, holds each command's path as its words in a
//! [`CommandPath`], and decides once whether each argument is a flag or a
//! positional argument ([`ArgumentKind`]). crumbkit's own tools read the
//! document through it, so a field that the producer renames or adds
//! reaches one reader.

use std::fmt;

use crumbkit::ToolName;
use crumbkit::commands::COMMANDS_LIST;
use serde::Deserialize;

#[cfg(test)]
mod tests;

/// The id of the document after its component, which is the tool's name,
/// such as `shelf/commands-list/v1` (ADR-0079).
const COMMANDS_LIST_NAME: &str = "commands-list/v1";

/// The start of any crumbkit document, which names its schema id.
#[derive(Deserialize)]
struct Head {
    /// The document's id.
    schema: String,
}

/// The `<tool>/commands-list/v1` document. serde ignores the fields that
/// the reader does not read.
#[derive(Deserialize)]
struct Document {
    /// One row for each visible command, in depth-first order.
    data: Vec<Command>,
    /// The number of commands in the branch, of which `data` holds a page.
    /// A listing whose tool did not count its rows leaves it out.
    total: Option<usize>,
    /// Whether the document leaves out commands. A document from a
    /// crumbkit release before the field existed has none.
    #[serde(default)]
    truncated: bool,
}

/// Every visible command of a tool, read from a whole
/// `<tool>/commands-list/v1` document.
///
/// ```
/// use crumbkit_markdown::commands::CommandsList;
///
/// let document = br#"{
///   "schema": "shelf/commands-list/v1",
///   "data": [{
///     "path": "shelf", "about": "Browse", "long_about": null,
///     "arguments": [], "examples": [], "columns": [], "form": null,
///     "exits": [], "effects": null
///   }],
///   "total": 1
/// }"#;
///
/// let list = CommandsList::read(document).unwrap();
/// assert_eq!(list.root().path.to_string(), "shelf");
/// ```
#[derive(Debug)]
pub struct CommandsList {
    /// The commands in depth-first order, the root first. It holds at
    /// least the root.
    commands: Vec<Command>,
}

impl CommandsList {
    /// Returns the commands of `input`, the bytes of a
    /// `<tool>/commands-list/v1` document that holds every command of its
    /// branch.
    ///
    /// The document's component must be the one that crumbkit gives the
    /// tool (ADR-0079): the first word of the paths, which is the name of
    /// the tool's root command, spelled as a document component, so the
    /// tool `shelf` prints `shelf/commands-list/v1`, also for a branch such
    /// as `shelf books`. A tool that runs below another program, as cargo
    /// crumbkit runs below `cargo`, takes the second word of a path, so its
    /// document, whose paths start with `cargo crumbkit`, is
    /// `crumbkit/commands-list/v1`.
    ///
    /// # Errors
    ///
    /// Returns a [`ReadError`] when `input` is not JSON of the document's
    /// shape, when it names another schema id or another tool's component,
    /// when it holds one page of a longer listing, or when it holds no
    /// command.
    //
    // RUST-10: a document does not say whether its tool runs below another
    // program, so the check accepts the second word of any path as well as
    // the first. It misses a document that names one of the tool's own
    // first-level commands as its component, such as `books/commands-list/v1`
    // from `shelf`. A field that names the tool replaces this once the
    // document carries one.
    pub fn read(input: &[u8]) -> Result<Self, ReadError> {
        let not_a_document = |error| ReadError::new(Reason::NotADocument(error));
        let head: Head = serde_json::from_slice(input).map_err(not_a_document)?;
        if head
            .schema
            .split_once('/')
            .is_none_or(|(_, rest)| rest != COMMANDS_LIST_NAME)
        {
            return Err(ReadError::new(Reason::OtherSchema { found: head.schema }));
        }
        let document: Document = serde_json::from_slice(input).map_err(not_a_document)?;
        let shown = document.data.len();
        if document.truncated || document.total.is_none_or(|total| shown < total) {
            return Err(ReadError::new(Reason::Page {
                shown,
                total: document.total,
            }));
        }
        let Some(first) = document.data.first() else {
            return Err(ReadError::new(Reason::Empty));
        };
        let component = head
            .schema
            .split_once('/')
            .map_or("", |(component, _)| component);
        let names_tool = |word: Option<&String>| word.is_some_and(|word| spells(word, component));
        let owned = names_tool(first.path.words().first())
            || document
                .data
                .iter()
                .any(|command| names_tool(command.path.words().get(1)));
        if !owned {
            return Err(ReadError::new(Reason::OtherSchema { found: head.schema }));
        }
        Ok(Self {
            commands: document.data,
        })
    }

    /// Returns the first command, the root of the listed branch, such as
    /// `shelf` for the whole tool or `shelf books` for one branch.
    #[must_use]
    pub fn root(&self) -> &Command {
        // `read` refuses a document without a command, so the list holds
        // the first command.
        &self.commands[0]
    }

    /// Returns every command in depth-first order, the root first.
    #[must_use]
    pub fn commands(&self) -> &[Command] {
        &self.commands
    }

    /// Returns every command in depth-first order, the root first.
    #[must_use]
    pub fn into_commands(self) -> Vec<Command> {
        self.commands
    }
}

/// Why [`CommandsList::read`] refuses a document.
///
/// Its `Display` names the reason in one sentence, such as `the document
/// holds no command`.
#[derive(Debug)]
pub struct ReadError {
    /// The reason.
    reason: Reason,
}

/// The reasons that a document cannot be read.
#[derive(Debug)]
pub(crate) enum Reason {
    /// The input is not JSON in the shape of a `<tool>/commands-list/v1`
    /// document.
    NotADocument(serde_json::Error),
    /// The input is a JSON document with another schema id, or with the
    /// component of another tool than its root command's.
    OtherSchema {
        /// The id that the document names.
        found: String,
    },
    /// The document is one page of a longer listing.
    Page {
        /// The rows that the document holds.
        shown: usize,
        /// The rows that the listing has, when the tool counted them.
        total: Option<usize>,
    },
    /// The document holds no command.
    Empty,
}

impl ReadError {
    /// Returns the error of `reason`.
    const fn new(reason: Reason) -> Self {
        Self { reason }
    }

    /// Returns the reason.
    pub(crate) const fn reason(&self) -> &Reason {
        &self.reason
    }
}

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.reason {
            Reason::NotADocument(_) => f.write_str(
                "the input is not the document that `commands list --all --json --full` prints",
            ),
            Reason::OtherSchema { found } => write!(
                f,
                "the input is a {found} document, which is not the commands-list/v1 document of the tool that its root command names"
            ),
            Reason::Page {
                shown,
                total: Some(total),
            } => write!(f, "the document holds {shown} of {total} commands"),
            Reason::Page { shown, total: None } => write!(
                f,
                "the document leaves out commands after its first {shown}"
            ),
            Reason::Empty => f.write_str("the document holds no command"),
        }
    }
}

/// A document that is not JSON of the right shape has `serde_json`'s error
/// as its source.
impl std::error::Error for ReadError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match &self.reason {
            Reason::NotADocument(error) => Some(error),
            Reason::OtherSchema { .. } | Reason::Page { .. } | Reason::Empty => None,
        }
    }
}

/// Reports whether crumbkit spells the tool name `name` as the document
/// component `component`, such as `my-tool` for `my_tool`.
fn spells(name: &str, component: &str) -> bool {
    // The spelling keeps the name's length, or is `tool` for a name
    // without an ASCII letter or digit, so a name that cannot match is not
    // spelled. `ToolName::new` keeps each name that it spells until the
    // process exits.
    let spellable = name.len() == component.len() || component == "tool";
    spellable && ToolName::new(name).document(COMMANDS_LIST).component() == component
}

/// The command line that runs a command, held as its words, such as
/// `shelf`, `books` and `list` for `shelf books list`. Its `Display` joins
/// the words with spaces, as help and `commands list` write the path.
///
/// A document's path holds at least one word and no empty word, because a
/// command's name never holds a space.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Deserialize)]
#[serde(try_from = "String")]
pub struct CommandPath {
    /// The words, the tool's name first.
    words: Vec<String>,
}

impl CommandPath {
    /// Returns the path of `line`, a command line such as `board call`,
    /// split at runs of whitespace, or `None` when it holds no word.
    #[must_use]
    pub fn parse(line: &str) -> Option<Self> {
        Self::from_words(line.split_whitespace())
    }

    /// Returns the path of `words`, the tool's name first, or `None` when
    /// there is no word or a word is empty or holds whitespace.
    #[must_use]
    pub fn from_words<W: Into<String>>(words: impl IntoIterator<Item = W>) -> Option<Self> {
        let words: Vec<String> = words.into_iter().map(Into::into).collect();
        let whole = !words.is_empty()
            && words
                .iter()
                .all(|word| !word.is_empty() && !word.contains(char::is_whitespace));
        whole.then_some(Self { words })
    }

    /// Returns the words, the tool's name first.
    #[must_use]
    pub fn words(&self) -> &[String] {
        &self.words
    }

    /// Returns the command's own name, its last word, such as `list`.
    #[must_use]
    pub fn name(&self) -> &str {
        // A path holds at least one word.
        self.words.last().map_or("", String::as_str)
    }

    /// Returns the path one word below this one, with `name` as its last
    /// word, such as `shelf books list` for `list` below `shelf books`. A
    /// name that holds a space names no listed command.
    #[must_use]
    pub fn child(&self, name: &str) -> Self {
        let mut words = self.words.clone();
        words.push(name.to_owned());
        Self { words }
    }

    /// Reports whether this path is exactly one word below `parent`, such
    /// as `shelf books list` below `shelf books`.
    #[must_use]
    pub fn is_child_of(&self, parent: &Self) -> bool {
        self.words.len() == parent.words.len() + 1 && self.words.starts_with(&parent.words)
    }

    /// Reports whether this path is below `other` by one word or more, such
    /// as `shelf books list` below `shelf`.
    #[must_use]
    pub fn is_below(&self, other: &Self) -> bool {
        self.words.len() > other.words.len() && self.words.starts_with(&other.words)
    }
}

impl TryFrom<String> for CommandPath {
    type Error = String;

    fn try_from(line: String) -> Result<Self, Self::Error> {
        let words: Vec<String> = line.split(' ').map(str::to_owned).collect();
        if words.iter().any(String::is_empty) {
            return Err(format!(
                "the path `{line}` holds an empty word; a path is command names joined by single spaces"
            ));
        }
        Ok(Self { words })
    }
}

impl fmt::Display for CommandPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.words.join(" "))
    }
}

/// The form of a command's document, which `commands list` writes as
/// `stream`, `bytes`, `headed` or `document`.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum Form {
    /// A stream of rows, one line for each.
    Stream,
    /// One document that holds bytes, which its text prints unchanged.
    Bytes,
    /// One document whose text prints each answer's bytes under a header.
    Headed,
    /// Any other document.
    Document,
    /// A word that a later crumbkit release writes for a form this one does
    /// not know. The reference prints no `Output:` line for it, as for
    /// `document`.
    #[serde(other)]
    Other,
}

/// One visible command.
#[derive(Debug, Deserialize)]
#[non_exhaustive]
pub struct Command {
    /// The command line that runs the command, such as `shelf books list`.
    pub path: CommandPath,
    /// The one-line description.
    pub about: Option<String>,
    /// The full description that `--help` shows.
    pub long_about: Option<String>,
    /// The arguments, in definition order. The root's row lists every
    /// global argument, and a lower row lists only the global arguments
    /// that its command defines.
    pub arguments: Vec<Argument>,
    /// The examples, in declared order.
    pub examples: Vec<Example>,
    /// The columns of the result.
    pub columns: Vec<Column>,
    /// The form of the command's document, or `None` for a command
    /// without a document.
    pub form: Option<Form>,
    /// The form of the text line that each row prints in place of a table
    /// row, or `None` when the rows print a table or the document comes
    /// from a crumbkit release before the field existed.
    #[serde(default)]
    pub line: Option<String>,
    /// The description of the child lines that help prints after
    /// `Children: `, or `None` when the rows print no child lines or the
    /// document comes from a crumbkit release before the field existed.
    #[serde(default)]
    pub children_help: Option<String>,
    /// The tool's own exit codes for the command.
    pub exits: Vec<Exit>,
    /// The effects, or `None` when the tool declares none.
    pub effects: Option<Effects>,
    /// The write guards, or `None` for a command that writes nothing or a
    /// document from a crumbkit release before the field existed.
    #[serde(default)]
    pub writes: Option<Writes>,
    /// The goal headings of the command's help page, which only the row of
    /// a command whose help prints them has (ADR-0168).
    #[serde(default)]
    pub goals: Vec<Goal>,
}

impl Command {
    /// Returns the command's positional arguments in order.
    pub fn positionals(&self) -> impl Iterator<Item = &Argument> {
        self.arguments.iter().filter(|argument| !argument.is_flag())
    }
}

/// One goal heading of a command's help page and the subcommands that the
/// page lists under it.
#[derive(Debug, PartialEq, Eq, Deserialize)]
#[non_exhaustive]
pub struct Goal {
    /// The heading, such as `Browse the catalogue`.
    pub heading: String,
    /// The names of the subcommands under the heading, such as `books`.
    pub commands: Vec<String>,
}

/// Whether an argument is a flag or a positional argument, which the
/// reader decides once from the name that help writes: a flag's name starts
/// with `-`.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ArgumentKind {
    /// A flag, such as `--all`.
    Flag {
        /// The name as help writes it: the long name, such as `--all`, or
        /// the short name, such as `-a`, of a flag that has only that.
        name: String,
        /// The short name, such as `-a`, or `None`.
        short: Option<String>,
    },
    /// A positional argument, such as `<ID>`.
    Positional {
        /// The name as help writes it, such as `<ID>`.
        name: String,
    },
}

/// One argument of a command.
#[derive(Debug, Deserialize)]
#[serde(from = "ArgumentRow")]
#[non_exhaustive]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the four flags are the four booleans of the document's argument object"
)]
pub struct Argument {
    /// Whether the argument is a flag or a positional argument, with its
    /// names.
    pub kind: ArgumentKind,
    /// The names of the values that one use of the argument takes, which is
    /// empty for a flag that takes no value.
    pub value_names: Vec<String>,
    /// Whether the command refuses a command line without the argument.
    pub required: bool,
    /// Whether the argument takes more than one value, or repeats.
    pub many: bool,
    /// The values that the argument takes when the caller leaves it out.
    pub defaults: Vec<String>,
    /// The values that the argument accepts, or empty when it accepts any.
    pub possible_values: Vec<String>,
    /// The one-line help.
    pub help: Option<String>,
    /// The full help that `--help` shows.
    pub long_help: Option<String>,
    /// Whether the argument also works after every subcommand.
    pub global: bool,
    /// The arguments that can be given in place of this one.
    pub one_of: Vec<String>,
    /// Whether the flag may be written without its value, which a row
    /// gives only for such a flag and a tool built with crumbkit before the
    /// field never gives (ADR-0282).
    pub value_optional: bool,
}

impl Argument {
    /// Returns the name as help writes it, such as `--all`, `-a` or `<ID>`.
    #[must_use]
    pub fn name(&self) -> &str {
        match &self.kind {
            ArgumentKind::Flag { name, .. } | ArgumentKind::Positional { name } => name,
        }
    }

    /// Returns the short name of a flag, such as `-a`, or `None`.
    #[must_use]
    pub fn short(&self) -> Option<&str> {
        match &self.kind {
            ArgumentKind::Flag { short, .. } => short.as_deref(),
            ArgumentKind::Positional { .. } => None,
        }
    }

    /// Reports whether the argument is a flag.
    #[must_use]
    pub const fn is_flag(&self) -> bool {
        matches!(self.kind, ArgumentKind::Flag { .. })
    }

    /// Reports whether the argument is a flag called `name`, its long name
    /// such as `--all` or its short name such as `-a`.
    #[must_use]
    pub fn is_called(&self, name: &str) -> bool {
        match &self.kind {
            ArgumentKind::Flag { name: own, short } => {
                own == name || short.as_deref() == Some(name)
            }
            ArgumentKind::Positional { .. } => false,
        }
    }
}

/// One argument as the document's row holds it, before the reader decides
/// its kind.
#[derive(Deserialize)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the four flags are the four booleans of the document's argument object"
)]
struct ArgumentRow {
    /// The name as help writes it, such as `--all`, `-a` or `<ID>`.
    name: String,
    /// The short form, such as `-n`.
    short: Option<String>,
    /// See [`Argument::value_names`].
    value_names: Vec<String>,
    /// See [`Argument::required`].
    required: bool,
    /// See [`Argument::many`].
    many: bool,
    /// See [`Argument::defaults`].
    defaults: Vec<String>,
    /// See [`Argument::possible_values`].
    possible_values: Vec<String>,
    /// See [`Argument::help`].
    help: Option<String>,
    /// See [`Argument::long_help`].
    long_help: Option<String>,
    /// See [`Argument::global`].
    global: bool,
    /// See [`Argument::one_of`].
    one_of: Vec<String>,
    /// See [`Argument::value_optional`].
    #[serde(default)]
    value_optional: bool,
}

impl From<ArgumentRow> for Argument {
    fn from(row: ArgumentRow) -> Self {
        let kind = if row.name.starts_with('-') {
            ArgumentKind::Flag {
                name: row.name,
                short: row.short,
            }
        } else {
            ArgumentKind::Positional { name: row.name }
        };
        Self {
            kind,
            value_names: row.value_names,
            required: row.required,
            many: row.many,
            defaults: row.defaults,
            possible_values: row.possible_values,
            help: row.help,
            long_help: row.long_help,
            global: row.global,
            one_of: row.one_of,
            value_optional: row.value_optional,
        }
    }
}

/// One example of a command.
#[derive(Debug, Deserialize)]
#[non_exhaustive]
pub struct Example {
    /// The full command line.
    pub command: String,
    /// The one-line description, which is empty when there is none.
    pub about: String,
}

/// One column of a command's result.
#[derive(Debug, Deserialize)]
#[non_exhaustive]
pub struct Column {
    /// The column's name.
    pub name: String,
    /// Whether `--long` adds the column.
    pub long: bool,
    /// The column's description.
    pub description: Option<String>,
}

/// One exit code of a command.
#[derive(Debug, Deserialize)]
#[non_exhaustive]
pub struct Exit {
    /// The exit code, or the first code of a range, which the document holds
    /// under `exit`.
    #[serde(rename = "exit")]
    pub first: u8,
    /// The last code of a range, which equals `first` for a single code. A
    /// document from a crumbkit version before the field existed has none,
    /// and its exit is a single code.
    pub last: Option<u8>,
    /// What the code means.
    pub meaning: String,
}

/// A command's effects, as the Model Context Protocol's tool annotations
/// name them.
#[derive(Clone, Copy, Debug, Deserialize)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the five flags are the five booleans of the document's effects object"
)]
#[non_exhaustive]
pub struct Effects {
    /// Whether the command changes nothing.
    pub read_only: bool,
    /// Whether the command may delete or overwrite data.
    pub destructive: bool,
    /// Whether a second run changes nothing more than the first.
    pub idempotent: bool,
    /// Whether the command reaches systems outside the tool.
    pub open_world: bool,
    /// Whether the command runs a program that the caller names. A document
    /// written before the field existed leaves it out, which reads as false.
    #[serde(default)]
    pub runs_program: bool,
}

/// The guards of a command that writes (ADR-0047).
#[derive(Clone, Debug, Deserialize)]
#[non_exhaustive]
pub struct Writes {
    /// Whether the command replaces existing data.
    pub replaces: bool,
    /// Whether the command takes a `--expect` version check. Tools built on
    /// crumbkit 0.10 or later always write `false`; older tools wrote `true`
    /// for crumbkit's own `--expect`.
    pub expect: bool,
    /// `all_or_none`, `per_item`, or `None` when the tool declares neither.
    pub items: Option<String>,
}
