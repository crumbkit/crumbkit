//! `cargo crumbkit tool-skill check`, which checks every command line in the
//! Markdown files of a tool's skill against the tool's real command tree
//! (ADR-0193, ADR-0200, ADR-0279).

use std::collections::HashSet;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use crumbkit::{Document, Line, Listing, Problem, Row};
use schemars::JsonSchema;
use serde::Serialize;

use crate::cargo;
use crate::cli::ToolSkillCheckArgs;
use crate::error::SkillError;
use crate::tool::{self, Tool};
use crate::tool_skill::tree::{CommandPath, Tree};

// `tool-skill draft` reads fences with the same rules, so it skips markers in
// a fenced example.
pub(super) mod markdown;
mod verify;
mod words;

pub(crate) use verify::SkipGroup;
use verify::{Dispatch, Pass};

#[cfg(test)]
mod tests;

/// The document that `cargo crumbkit tool-skill check` prints: one row for each
/// command line of the tool in the skill's files, the failing ones first. Its
/// schema is `crates/cargo-crumbkit/schemas/tool-skill-check-v1.json`.
pub(crate) const TOOL_SKILL_CHECK: Document<Listing<Checked, Summary>> = Document::new(
    "crumbkit",
    "tool-skill-check",
    1,
    "Each command line of a tool in its skill's Markdown files, and why it fails.",
)
.only_problems();

/// The skill folder in the binary's package, when `--skill` names no path.
const FOLDER: &str = "skill";

/// The file that every skill holds. A folder without a Markdown file fails
/// as a folder without this file.
const SKILL: &str = "SKILL.md";

/// The prompt that a shell example may put before a command line, which
/// the check drops.
const PROMPT: &str = "$ ";

/// One command line of the tool in a skill file, and the reason that it
/// fails.
#[derive(Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub(crate) struct Checked {
    /// The path of the skill file.
    file: String,
    /// The line of the skill file that holds the command line, counted from 1.
    line: u64,
    /// The command line as the skill file writes it.
    span: String,
    /// Why the command line does not match the tool's commands, or null when it matches.
    reason: Option<String>,
}

impl Row for Checked {
    const COLUMNS: &'static [&'static str] = &["file", "line", "span", "reason"];
    const PROBLEM: Option<Problem<Self>> = Some(Problem::field("reason"));
    const LINE: Option<Line<Self>> =
        Some(Line::new("<FILE>:<LINE>: <SPAN>: <REASON>", |checked| {
            Some(checked.text_line())
        }));
}

impl Checked {
    /// Returns the row's text line, which names the file, the line, the
    /// command line and the reason, or `ok` when it matches.
    fn text_line(&self) -> String {
        let reason = self.reason.as_deref().unwrap_or("ok");
        format!("{}:{}: {}: {reason}", self.file, self.line, self.span)
    }
}

/// The figures of one check: the path, the tools, and how many command
/// lines it checked, failed and skipped.
#[derive(Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub(crate) struct Summary {
    /// The path of the skill file, or of the folder whose Markdown files were checked.
    file: String,
    /// The names that the tools' root commands run as, which start the checked command lines, such as `shelf` or `shelf and till`.
    tool: String,
    /// The command lines of the tools in the checked files, apart from the skipped ones.
    checked: u64,
    /// The command lines that do not match the tools' commands.
    failed: u64,
    /// The command lines of the groups that --skip-group names, which were not checked; present only when --skip-group is given.
    #[serde(skip_serializing_if = "Option::is_none")]
    skipped: Option<u64>,
}

/// Prints one sentence, such as `Checked 12 shelf command lines in
/// skill/SKILL.md, and 1 failed.`, or `Checked 240 shelf and till command
/// lines in skills, 2 failed and 3 were skipped.` when `--skip-group` is
/// given.
impl fmt::Display for Summary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Checked {} {} command lines in {}, ",
            self.checked, self.tool, self.file
        )?;
        match self.skipped {
            None => write!(f, "and {} failed.", self.failed),
            Some(skipped) => {
                let verb = if skipped == 1 { "was" } else { "were" };
                write!(f, "{} failed and {skipped} {verb} skipped.", self.failed)
            }
        }
    }
}

/// A dispatcher whose commands a skill may name in a short form, which
/// `--short-form` names, such as `board call`: `board tasks add` then runs
/// `board call tasks.add`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ShortForm {
    /// The dispatcher's path, its words such as `board` and `call`.
    dispatcher: CommandPath,
}

impl ShortForm {
    /// Returns the short form of the dispatcher whose command line is
    /// `dispatcher`.
    #[cfg(test)]
    pub(crate) fn new(dispatcher: &str) -> Self {
        Self {
            dispatcher: CommandPath::parse(dispatcher).unwrap(),
        }
    }

    /// Reads `value`, the dispatcher's command line, such as `board call`.
    ///
    /// # Errors
    ///
    /// Returns the reason when `value` holds fewer than two words.
    pub(crate) fn parse(value: &str) -> Result<Self, String> {
        match CommandPath::parse(value) {
            Some(dispatcher) if dispatcher.words().len() >= 2 => Ok(Self { dispatcher }),
            _ => Err(format!(
                "`{value}` needs the root's name and the dispatcher below it, such as `board call`"
            )),
        }
    }

    /// Returns the words of the dispatcher, the root's name first.
    pub(crate) fn words(&self) -> &[String] {
        self.dispatcher.words()
    }

    /// Returns the name of the root, the first word of the dispatcher.
    fn root(&self) -> &str {
        self.words().first().map_or("", String::as_str)
    }

    /// Returns the words of the dispatcher after the root, such as `call`.
    fn after(&self) -> impl Iterator<Item = &str> {
        self.words().iter().skip(1).map(String::as_str)
    }
}

/// The rules that `--short-form` and `--skip-group` add to the check.
#[derive(Debug, Default)]
pub(crate) struct Rules {
    /// The dispatchers whose short form a skill may write.
    pub(crate) short_forms: Vec<ShortForm>,
    /// The groups whose command lines pass unchecked.
    pub(crate) skipped: Vec<SkipGroup>,
}

impl Rules {
    /// Returns what the check knows about dispatchers besides the trees.
    fn dispatch(&self) -> Dispatch {
        Dispatch {
            named: self
                .short_forms
                .iter()
                .map(|form| form.dispatcher.clone())
                .collect(),
            skipped: self.skipped.clone(),
        }
    }
}

/// One tool that the check reads command lines of: its command tree and
/// the name of its binary.
#[derive(Debug)]
pub(crate) struct Target {
    /// The tool's command tree.
    tree: Tree,
    /// The name of the tool's binary, such as `shelf` or `cargo-crumbkit`.
    bin: String,
}

impl Target {
    /// Returns the tool whose tree is `tree` and whose binary is `bin`.
    pub(crate) fn new(tree: Tree, bin: &str) -> Self {
        Self {
            tree,
            bin: bin.to_owned(),
        }
    }

    /// Reports whether a command line whose first word is `first` and whose
    /// second word is `second` belongs to the tool. Its first word must be
    /// the name of the tool's root command. When the root's name is not the
    /// binary's, the tool runs under another program, as cargo-crumbkit
    /// runs as `cargo crumbkit`, and that program has commands of its own,
    /// such as `cargo test`. A command line then also needs a second word
    /// that names a subcommand of the root.
    fn reads(&self, first: &str, second: Option<&str>) -> bool {
        let root = &self.tree.root().path;
        first == self.tree.name()
            && (self.owns_root()
                || second.is_some_and(|second| self.tree.command(&root.child(second)).is_some()))
    }

    /// Reports whether every command line that starts with the root's
    /// name belongs to the tool, because the binary runs as that name.
    fn owns_root(&self) -> bool {
        self.tree.name() == self.bin
    }

    /// Returns the command lines one word below the root.
    fn first_level(&self) -> impl Iterator<Item = &str> {
        let root = &self.tree.root().path;
        self.tree
            .commands()
            .filter(move |command| command.path.is_child_of(root))
            .map(|command| command.path.name())
    }
}

/// Reads the command tree of each tool, and checks every command line of
/// the tools in the Markdown file or folder that `--skill` names.
///
/// With `--bin`, it builds that binary of the current workspace, as `weigh`
/// does, and checks the `skill` folder of the binary's package when
/// `--skill` names no path. With `--installed`, it builds nothing and reads
/// each tool from the binary of that name on `PATH`. Either way the only
/// command that it runs of a tool is `commands list --all --json --full`,
/// with a cleared environment and temporary XDG folders, in the current
/// folder.
///
/// # Errors
///
/// Returns the [`SkillError`] of a build that fails, of a name that is not
/// on `PATH`, of a binary that cannot run or lists no commands, of two
/// tools that read the same command lines, or of a skill file or folder
/// that cannot be read.
pub(crate) fn check(args: &ToolSkillCheckArgs) -> Result<Listing<Checked, Summary>, SkillError> {
    let rules = Rules {
        short_forms: args.short_form.clone(),
        skipped: args.skip_group.clone(),
    };
    if let Some(bin) = &args.bin {
        let built = cargo::build(&cargo::program(), bin)?;
        let path = args
            .skill
            .clone()
            .unwrap_or_else(|| built.package.join(FOLDER));
        let files = read(&path)?;
        let targets = [Target::new(tree(&built.executable)?, bin)];
        return Ok(listing(&path, &files, &targets, &rules));
    }
    // clap requires --skill with --installed.
    let path = args.skill.clone().unwrap_or_else(|| PathBuf::from(FOLDER));
    let files = read(&path)?;
    let targets = args
        .installed
        .iter()
        .map(|name| Ok(Target::new(tree(&tool::installed(name)?)?, name)))
        .collect::<Result<Vec<_>, SkillError>>()?;
    claims(&targets)?;
    Ok(listing(&path, &files, &targets, &rules))
}

/// Returns the command tree of the binary at `binary`, read from its
/// `commands list --all --json --full` run.
///
/// # Errors
///
/// Returns the [`SkillError`] of a binary that cannot run or lists no
/// commands.
fn tree(binary: &Path) -> Result<Tree, SkillError> {
    let tool = Tool::new(binary, &std::env::temp_dir())?;
    let document = tool.document()?;
    Ok(Tree::read(&document).map_err(|error| tool.unreadable_commands_list(&error))?)
}

/// Checks that no two of `targets` read the same command lines: two tools
/// whose roots have one name, unless both run under another program, as
/// two cargo subcommands run under `cargo`, with no subcommand name in
/// common.
///
/// # Errors
///
/// Returns [`SkillError::SharedRoot`] naming the first two tools that do.
fn claims(targets: &[Target]) -> Result<(), SkillError> {
    for (index, first) in targets.iter().enumerate() {
        for second in &targets[index + 1..] {
            let root = first.tree.name();
            let shared = root == second.tree.name()
                && (first.owns_root()
                    || second.owns_root()
                    || first
                        .first_level()
                        .any(|name| second.first_level().any(|other| other == name)));
            if shared {
                return Err(SkillError::SharedRoot {
                    root: root.to_owned(),
                    first: first.bin.clone(),
                    second: second.bin.clone(),
                });
            }
        }
    }
    Ok(())
}

/// Returns the path and text of each skill file that `path` names, in path
/// order. A folder gives every Markdown file in it and its subfolders. The
/// walk follows a symbolic link to a folder and reads each folder once, so
/// a link that loops ends, and it skips every entry whose name starts with
/// `.`. Each path goes through the links that reached it. Any other path is
/// read as one file.
///
/// # Errors
///
/// Returns [`SkillError::Unreadable`] with the file, folder or link that
/// cannot be read, so a path that does not exist and a link whose target
/// does not exist fail naming themselves. A folder that holds no Markdown
/// file fails as its missing `SKILL.md`.
fn read(path: &Path) -> Result<Vec<(PathBuf, String)>, SkillError> {
    let mut files = Vec::new();
    if path.is_dir() {
        collect(path, &mut HashSet::new(), &mut files)?;
        files.sort();
        if files.is_empty() {
            files.push(path.join(SKILL));
        }
    } else {
        files.push(path.to_path_buf());
    }
    files
        .into_iter()
        .map(|file| match fs::read_to_string(&file) {
            Ok(text) => Ok((file, text)),
            Err(error) => Err(SkillError::Unreadable { path: file, error }),
        })
        .collect()
}

/// Adds the Markdown files under `dir` and its subfolders to `files`, in
/// path order, skipping each entry whose name starts with `.`. It follows a
/// symbolic link to a folder, and `visited` holds the canonical path of
/// each folder already read, so a folder that two paths reach is read once,
/// at the first in path order.
fn collect(
    dir: &Path,
    visited: &mut HashSet<PathBuf>,
    files: &mut Vec<PathBuf>,
) -> Result<(), SkillError> {
    let failed = |path: &Path| {
        let path = path.to_path_buf();
        move |error| SkillError::Unreadable { path, error }
    };
    if !visited.insert(fs::canonicalize(dir).map_err(failed(dir))?) {
        return Ok(());
    }
    let mut entries = fs::read_dir(dir)
        .map_err(failed(dir))?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<Vec<_>, _>>()
        .map_err(failed(dir))?;
    entries.sort();
    for path in entries {
        if path
            .file_name()
            .is_some_and(|name| name.as_encoded_bytes().starts_with(b"."))
        {
            continue;
        }
        // The metadata follows a link, so a link to a folder is walked and
        // a link whose target does not exist fails here, naming the link.
        if fs::metadata(&path).map_err(failed(&path))?.is_dir() {
            collect(&path, visited, files)?;
        } else if markdown(&path) {
            files.push(path);
        }
    }
    Ok(())
}

/// Returns whether `path` has the extension `md`, in any ASCII case.
fn markdown(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("md"))
}

/// One command line of a tool in a skill file, after the check.
enum Found {
    /// The line was checked and gives a row.
    Checked(Checked),
    /// The line runs a command of a skipped group, so it was not checked.
    Skipped,
}

/// Returns the rows and summary of the command lines of `targets` in
/// `files`, the skill files that `path` names, each with its text, with the
/// short forms and skipped groups of `rules`.
///
/// A command line is an inline code span, or a line of a fenced block, whose
/// first word is the name of a tool's root command, after a `$ ` prompt if
/// it has one, and which [`Target::reads`] gives to that tool.
fn listing(
    path: &Path,
    files: &[(PathBuf, String)],
    targets: &[Target],
    rules: &Rules,
) -> Listing<Checked, Summary> {
    let dispatch = rules.dispatch();
    let mut skipped = 0;
    let mut rows: Vec<Checked> = Vec::new();
    for (file, text) in files {
        for line in file_rows(&file.display().to_string(), text, targets, rules, &dispatch) {
            match line {
                Found::Checked(row) => rows.push(row),
                Found::Skipped => skipped += 1,
            }
        }
    }
    // The failing rows come first (OUTPUT-3). The sort is stable, so each
    // group keeps path order and then line order.
    rows.sort_by_key(|row| row.reason.is_none());
    let count = |n: usize| u64::try_from(n).unwrap_or(u64::MAX);
    let summary = Summary {
        file: path.display().to_string(),
        tool: names(targets),
        checked: count(rows.len()),
        failed: count(rows.iter().filter(|row| row.reason.is_some()).count()),
        skipped: (!rules.skipped.is_empty()).then(|| count(skipped)),
    };
    Listing::from_all(rows, None)
        .described("command lines")
        .summary(summary)
}

/// Returns the names of the tools' roots, each once, joined as prose, such
/// as `shelf`, `shelf and till` or `board, mxv and shelf`.
fn names(targets: &[Target]) -> String {
    let mut names: Vec<&str> = Vec::new();
    for target in targets {
        let name = target.tree.name();
        if !names.contains(&name) {
            names.push(name);
        }
    }
    match names.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => names.concat(),
    }
}

/// Returns one line for each command line of `targets` in `text`, the
/// skill file at `file`, in line order.
///
/// A line of a fenced block whose quote is still open at its end is read
/// with the following lines of the same block, joined by newlines, until
/// the quote closes or the block ends, as a shell reads a quoted string
/// across lines. Its row names its first line and that line's text. Only
/// a line whose first words name a target's command is joined, so prose or
/// output with an apostrophe, such as `It's done.`, takes no later line.
fn file_rows(
    file: &str,
    text: &str,
    targets: &[Target],
    rules: &Rules,
    dispatch: &Dispatch,
) -> Vec<Found> {
    let target = |first: Option<&str>, second: Option<&str>| {
        targets
            .iter()
            .find(|target| first.is_some_and(|first| target.reads(first, second)))
    };
    let mut found = Vec::new();
    let mut codes = markdown::code(text).into_iter().peekable();
    while let Some(code) = codes.next() {
        let span = code.text.strip_prefix(PROMPT).unwrap_or(&code.text);
        let mut joined = span.to_owned();
        let mut split = words::split(&joined);
        let mut plain = span.split_whitespace();
        let names_target = target(plain.next(), plain.next()).is_some();
        while split == Err(words::UNCLOSED)
            && names_target
            && code.block.is_some()
            && let Some(next) = codes.next_if(|next| next.block == code.block)
        {
            joined.push('\n');
            joined.push_str(&next.text);
            split = words::split(&joined);
        }
        let reason = match split {
            Ok(words) => {
                let Some(target) = target(
                    words.first().map(String::as_str),
                    words.get(1).map(String::as_str),
                ) else {
                    continue;
                };
                let words = expand(&target.tree, words, &rules.short_forms);
                match verify::verify(&target.tree, &words, dispatch) {
                    Ok(Pass::Matched) => None,
                    Ok(Pass::Skipped) => {
                        found.push(Found::Skipped);
                        continue;
                    }
                    Err(reason) => Some(reason),
                }
            }
            Err(reason) => {
                if !names_target {
                    continue;
                }
                Some(reason.to_owned())
            }
        };
        found.push(Found::Checked(Checked {
            file: file.to_owned(),
            // A `usize` always fits in a `u64` on the 32-bit and 64-bit
            // platforms that Rust supports, so the conversion never
            // saturates.
            line: u64::try_from(code.line).unwrap_or(u64::MAX),
            span: span.to_owned(),
            reason,
        }));
    }
    found
}

/// Returns `words`, a command line of `tree`'s tool, with a short form of
/// one of `forms` read as the dispatched command it stands for.
///
/// With the short form `board call`, `board tasks add` stands for `board
/// call tasks.add`: the first word after the root's own flags, `tasks`, is
/// no command of the root, and the word after it, `add`, is no flag. The
/// root's flags and their values stay where they are, so `board -C <DIR>
/// tasks add` stands for `board -C <DIR> call tasks.add`. A line whose
/// words make no `group.name`, such as `board lsit /books`, and a line of
/// clap's `help` subcommand stay as written. Any other line,
/// such as one with a flag that the root does not take, is returned as it
/// is, and the check then reports it.
//
// RUST-10: the reader skips each root flag as one word, with the words of
// its value names after it unless the word holds `=`. It misses grouped
// short flags such as `-qC <DIR>` and a value joined to a short flag such
// as `-C<DIR>`, and returns such a line as it is, so the line fails on the
// group's word. Reading the root's flags with the walk that `verify` uses
// replaces this once a skill needs those forms.
fn expand(tree: &Tree, words: Vec<String>, forms: &[ShortForm]) -> Vec<String> {
    let root = tree.name();
    let Some(form) = forms.iter().find(|form| form.root() == root) else {
        return words;
    };
    let mut index = 1;
    while let Some(word) = words.get(index)
        && word.starts_with('-')
    {
        let (name, inline) = word
            .split_once('=')
            .map_or((word.as_str(), false), |(name, _)| (name, true));
        let Some(flag) = tree
            .root()
            .arguments
            .iter()
            .find(|argument| argument.is_called(name))
        else {
            return words;
        };
        index += 1 + if inline { 0 } else { flag.value_names.len() };
    }
    let (Some(group), Some(name)) = (words.get(index), words.get(index + 1)) else {
        return words;
    };
    let dispatched = format!("{group}.{name}");
    // clap's `help` subcommand is not in the list, and a word that is no
    // `group.name`, such as one made from `lsit /books`, would fill the
    // dispatcher's positional and pass, so both lines stay as written.
    if name.starts_with('-')
        || group == verify::HELP
        || group.contains('.')
        || verify::capability(&dispatched).is_none()
        || tree.command(&tree.root().path.child(group)).is_some()
    {
        return words;
    }
    let mut expanded = words[..index].to_vec();
    expanded.extend(form.after().map(str::to_owned));
    expanded.push(dispatched);
    expanded.extend_from_slice(&words[index + 2..]);
    expanded
}
