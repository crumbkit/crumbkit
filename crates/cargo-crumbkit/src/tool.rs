//! Runs the tool's built binary, as an agent would, to read its command tree
//! and to measure its help pages.

use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use crumbkit::Document;
use crumbkit_process::Capture;
use serde::Deserialize;
use tempfile::TempDir;

use crate::bounded::{self, Bounds, Ended, Exited};
use crate::error::{ToolError, WeighError};

#[cfg(test)]
mod tests;

/// The XDG base directory variables that each run sets, with the name of the
/// directory in the temporary directory that each one points at.
const XDG: [(&str, &str); 4] = [
    ("XDG_CONFIG_HOME", "config"),
    ("XDG_DATA_HOME", "data"),
    ("XDG_STATE_HOME", "state"),
    ("XDG_CACHE_HOME", "cache"),
];

/// The most bytes that one run of the tool may print to standard output.
/// The largest output that cargo crumbkit reads is the tool's
/// `commands list --all --json --full` document, which stays below a
/// megabyte for every crumbkit tool. A run that prints more is stopped and
/// fails with [`ToolError::RunOutputLimit`], so a help page is never
/// weighed from cut output.
const TOOL_OUTPUT_LIMIT: usize = 16 * 1024 * 1024;

/// The most bytes of the tool's standard error that a run keeps. cargo
/// crumbkit reads none of it, and the limit keeps a noisy tool from filling
/// memory; older bytes are dropped.
const TOOL_STDERR_LIMIT: usize = 64 * 1024;

/// How long one run of the tool may take. Every command that cargo
/// crumbkit runs prints a help page or a document without waiting for
/// input, so the deadline only catches a tool that hangs, and leaves room
/// for a first run on a loaded machine. A run that takes longer is stopped
/// and fails with [`ToolError::RunTimedOut`].
const TOOL_DEADLINE: Duration = Duration::from_secs(60);

/// The words after the binary that list every visible command with its
/// examples as JSON.
const COMMANDS_LIST_ARGS: [&str; 5] = ["commands", "list", "--all", "--json", "--full"];

/// The words after the binary that list the figures of every command in a
/// usage log as JSON, which `--log <FILE>` follows.
const SELF_FIGURES_LIST_ARGS: [&str; 5] = ["self", "figures", "list", "--all", "--json"];

/// One visible command of the tool, as `commands list` prints it.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Listed {
    /// The command line that runs the command, such as `shelf books list`.
    pub(crate) path: String,
    /// The command lines of the command's examples, such as
    /// `shelf books list --all`.
    pub(crate) examples: Vec<String>,
}

/// The `<tool>/commands-list/v1` document, with only the fields that `weigh`
/// reads. serde ignores the other fields.
#[derive(Deserialize)]
struct CommandsDocument {
    /// The document's id.
    schema: String,
    /// One row for each visible command, in depth-first order.
    data: Vec<CommandRow>,
}

/// One row of the `<tool>/commands-list/v1` document.
#[derive(Deserialize)]
struct CommandRow {
    /// The command line that runs the command.
    path: String,
    /// The command's examples.
    examples: Vec<CommandExample>,
}

/// One example of a row of the `<tool>/commands-list/v1` document.
#[derive(Deserialize)]
struct CommandExample {
    /// The example's command line, with words quoted for a POSIX shell.
    command: String,
}

/// The figures of one command in a usage log, as `self figures list` prints
/// them, with only the fields that `weigh` reads. serde ignores the other
/// fields.
#[derive(Debug, PartialEq, Eq, Deserialize)]
pub(crate) struct Used {
    /// The command path below the tool's name, such as `books show`, or the
    /// tool's name for its root command.
    pub(crate) command: String,
    /// The runs that did not print a help page.
    pub(crate) runs: u64,
    /// The help pages that each run's session read since its last run that
    /// printed no help page, summed over the runs.
    pub(crate) help_before: u64,
    /// The 95th percentile of the bytes that the runs wrote to standard
    /// output, or `None` when no run printed a result.
    pub(crate) p95_out_bytes: Option<u64>,
}

/// The `<tool>/self-figures-list/v1` document, with only the fields that
/// `weigh` reads.
#[derive(Deserialize)]
struct FiguresDocument {
    /// The document's id.
    schema: String,
    /// One row for each command in the log.
    data: Vec<Used>,
}

/// The tool's built binary, which runs with a cleared environment and XDG
/// directories in a temporary directory, so a run never reads the person's
/// aliases or writes to their usage log.
pub(crate) struct Tool {
    /// The path of the binary.
    binary: PathBuf,
    /// The temporary directory that holds the XDG directories, which every
    /// run of one `weigh` shares, and which is deleted when the value drops.
    xdg: TempDir,
    /// The deadline and output limit of each run.
    bounds: Bounds,
}

impl Tool {
    /// Returns the tool whose binary is at `binary`, with fresh XDG
    /// directories in a new temporary directory inside `temp`, which `weigh`
    /// gives as the system's temporary directory.
    ///
    /// # Errors
    ///
    /// Returns [`ToolError::NoTempDir`] when the XDG directories cannot be
    /// created.
    pub(crate) fn new(binary: &Path, temp: &Path) -> Result<Self, ToolError> {
        Self::within(binary, temp, Bounds::new(TOOL_OUTPUT_LIMIT, TOOL_DEADLINE))
    }

    /// Returns the tool as [`Tool::new`] does, whose runs stop at `bounds`.
    ///
    /// # Errors
    ///
    /// Returns [`ToolError::NoTempDir`] when the XDG directories cannot be
    /// created.
    pub(crate) fn within(binary: &Path, temp: &Path, bounds: Bounds) -> Result<Self, ToolError> {
        let xdg = TempDir::new_in(temp).map_err(|error| ToolError::NoTempDir { error })?;
        for (_, name) in XDG {
            #[expect(
                clippy::disallowed_methods,
                reason = "the tool owns its temporary XDG directories"
            )]
            fs::create_dir_all(xdg.path().join(name))
                .map_err(|error| ToolError::NoTempDir { error })?;
        }
        Ok(Self {
            binary: binary.to_path_buf(),
            xdg,
            bounds,
        })
    }

    /// Returns every visible command of the tool in depth-first order from
    /// the root, read from `<binary> commands list --all --json --full`.
    ///
    /// # Errors
    ///
    /// Returns [`ToolError::ToolUnavailable`] when the binary cannot start,
    /// and [`ToolError::NoCommandsList`] when the run fails or prints no
    /// `<tool>/commands-list/v1` document, such as for a tool that does not
    /// mount `commands list`.
    pub(crate) fn commands(&self) -> Result<Vec<Listed>, ToolError> {
        let document = self.document()?;
        listed(&document).ok_or_else(|| self.no_commands_list())
    }

    /// Returns the bytes that `<binary> commands list --all --json --full`
    /// prints, which `docs` renders as the tool's reference.
    ///
    /// # Errors
    ///
    /// Returns [`ToolError::ToolUnavailable`] when the binary cannot start,
    /// and [`ToolError::NoCommandsList`] when the run exits with a failure,
    /// such as for a tool that does not mount `commands list`.
    pub(crate) fn document(&self) -> Result<Vec<u8>, ToolError> {
        let output = self.run(&self.after_subcommand(&COMMANDS_LIST_ARGS))?;
        if output.success() {
            Ok(output.stdout)
        } else {
            Err(self.no_commands_list())
        }
    }

    /// Returns the command line of the tool's `commands list` run, such as
    /// `shelf commands list --all --json --full`.
    pub(crate) fn commands_line(&self) -> String {
        self.line(&COMMANDS_LIST_ARGS)
    }

    /// Returns the command line of a run of the binary with `args` after
    /// the tool's root, such as `shelf commands list`, or `cargo crumbkit
    /// commands list` for a cargo subcommand.
    fn line(&self, args: &[&str]) -> String {
        let name = self.name();
        let root = match self.subcommand() {
            Some(subcommand) => vec!["cargo".to_owned(), subcommand],
            None => vec![name],
        };
        quoted_line(root.iter().map(String::as_str).chain(args.iter().copied()))
    }

    /// Returns `args`, the words after the tool's root command, with the
    /// word that cargo passes first to a cargo subcommand, such as
    /// `crumbkit`, put before them, so the run reaches the same command for
    /// a plain binary and for a cargo subcommand.
    fn after_subcommand(&self, args: &[&str]) -> Vec<String> {
        self.subcommand()
            .into_iter()
            .chain(args.iter().map(|word| (*word).to_owned()))
            .collect()
    }

    /// Returns the word that cargo passes first to the binary when the
    /// binary is a cargo subcommand, such as `crumbkit` for
    /// `cargo-crumbkit`, or `None` for any other binary.
    ///
    /// cargo runs `cargo crumbkit weigh` as `cargo-crumbkit crumbkit weigh`,
    /// so the tool's root command is `cargo` and its commands sit below
    /// that word. A command path that `commands list` prints already starts
    /// with `cargo crumbkit`, so only the runs at fixed paths need it.
    fn subcommand(&self) -> Option<String> {
        let stem = self.binary.file_stem()?.to_str()?;
        stem.strip_prefix("cargo-")
            .filter(|rest| !rest.is_empty())
            .map(str::to_owned)
    }

    /// Returns the failure of a `commands list` run that gives no document.
    pub(crate) fn no_commands_list(&self) -> ToolError {
        ToolError::NoCommandsList {
            line: self.commands_line(),
        }
    }

    /// Returns the figures of each command in the usage log at `log`, read
    /// from `<binary> self figures list --all --json --log <log>`, with
    /// `--since <since>` when `since` is given.
    ///
    /// The run has the temporary XDG directories, so its own line goes to
    /// the temporary state directory and never to the log it reads.
    ///
    /// # Errors
    ///
    /// Returns [`ToolError::ToolUnavailable`] when the binary cannot start,
    /// and [`WeighError::NoUsageFigures`] when the run fails or prints no
    /// `<tool>/self-figures-list/v1` document, such as for a tool that does
    /// not mount `self figures list` or a `since` that the tool refuses.
    pub(crate) fn figures(&self, log: &Path, since: Option<&str>) -> Result<Vec<Used>, WeighError> {
        let log = log.to_string_lossy();
        let mut args: Vec<&str> = SELF_FIGURES_LIST_ARGS.to_vec();
        args.extend(["--log", &log]);
        if let Some(since) = since {
            args.extend(["--since", since]);
        }
        let output = self.run(&self.after_subcommand(&args))?;
        let figures = if output.success() {
            used(&output.stdout)
        } else {
            None
        };
        figures.ok_or_else(|| WeighError::NoUsageFigures {
            line: self.line(&args),
        })
    }

    /// Returns the file name of the binary, which stands for the tool's
    /// name in the command lines that a failure names.
    fn name(&self) -> String {
        self.binary
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned())
    }

    /// Returns the number of bytes that the tool writes to standard output
    /// for the command at `path`, such as `shelf books list`, followed by
    /// `flag`, `-h` or `--help`.
    ///
    /// # Errors
    ///
    /// Returns [`ToolError::ToolUnavailable`] when the binary cannot start,
    /// and [`WeighError::HelpFailed`] when the run exits with a failure.
    pub(crate) fn help_bytes(&self, path: &str, flag: &str) -> Result<u64, WeighError> {
        // The first word of the path is the tool's name, which the binary
        // stands for. A command's name never holds a space, because help and
        // `commands list` join the names with spaces.
        let mut args: Vec<String> = path.split(' ').skip(1).map(str::to_owned).collect();
        args.push(flag.to_owned());
        let output = self.run(&args)?;
        if !output.success() {
            return Err(WeighError::HelpFailed {
                line: quoted_line(path.split(' ').chain([flag])),
                status: output.status(),
            });
        }
        // A `usize` always fits in a `u64` on the 32-bit and 64-bit
        // platforms that Rust supports, so the conversion never saturates.
        Ok(u64::try_from(output.stdout.len()).unwrap_or(u64::MAX))
    }

    /// Runs the binary with `args`, a cleared environment and the XDG
    /// directories, with no standard input, within the tool's deadline and
    /// output limit, and returns how it exited and what it printed.
    ///
    /// # Errors
    ///
    /// Returns [`ToolError::ToolUnavailable`] when the binary cannot start,
    /// [`ToolError::RunTimedOut`] when the run passes its deadline, and
    /// [`ToolError::RunOutputLimit`] when it prints more than its limit.
    fn run(&self, args: &[String]) -> Result<Exited, ToolError> {
        #[expect(
            clippy::disallowed_methods,
            reason = "this module owns the runs of the tool's binary, which crate::bounded runs with a deadline and an output limit"
        )]
        let mut command = Command::new(&self.binary);
        command.args(args).env_clear();
        for (variable, name) in XDG {
            command.env(variable, self.xdg.path().join(name));
        }
        let line = || {
            let name = self.name();
            quoted_line(std::iter::once(name.as_str()).chain(args.iter().map(String::as_str)))
        };
        match bounded::run(command, Capture::tail(TOOL_STDERR_LIMIT), self.bounds) {
            Ok(Ended::Exited(exited)) => Ok(exited),
            Ok(Ended::TimedOut) => Err(ToolError::RunTimedOut {
                line: line(),
                seconds: bounded::seconds(self.bounds.deadline()),
            }),
            Ok(Ended::OverLimit) => Err(ToolError::RunOutputLimit {
                line: line(),
                limit: self.bounds.output_limit(),
            }),
            Err(error) => Err(ToolError::ToolUnavailable {
                binary: self.binary.clone(),
                error: bounded::io_error(error),
            }),
        }
    }
}

/// Returns `words` as one command line, with each word that a POSIX shell
/// would split or expand quoted as crumbkit quotes a step's words, such as
/// `shelf self figures list --log '/work/usage log.jsonl'`. A word that
/// needs no quotes is written as it is.
pub(crate) fn quoted_line<'w>(words: impl IntoIterator<Item = &'w str>) -> String {
    words
        .into_iter()
        .map(crumbkit::help::quote)
        .collect::<Vec<_>>()
        .join(" ")
}

/// Returns the path of the installed tool called `name`: the first
/// executable file of that name in the folders that `PATH` lists.
///
/// # Errors
///
/// Returns [`ToolError::NotInstalled`] when no folder of `PATH` holds one.
pub(crate) fn installed(name: &str) -> Result<PathBuf, ToolError> {
    #[expect(
        clippy::disallowed_methods,
        reason = "this module owns the search of PATH for an installed tool"
    )]
    let path = std::env::var_os("PATH").unwrap_or_default();
    find(name, &path).ok_or_else(|| ToolError::NotInstalled {
        name: name.to_owned(),
    })
}

/// Returns the first executable file called `name` in the folders that
/// `path`, a value of `PATH`, lists, or `None` when there is none.
///
/// A name that holds a path separator, or that is empty, `.` or `..`, names
/// no installed tool, so `--installed` never runs a file by its path. The
/// search skips each folder of `path` that is not absolute, such as an
/// empty entry, which a shell reads as the current folder, so the program
/// never comes from the folder that the check runs in.
fn find(name: &str, path: &OsStr) -> Option<PathBuf> {
    if name.is_empty() || name == "." || name == ".." || name.contains(std::path::is_separator) {
        return None;
    }
    let file = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    std::env::split_paths(path)
        .filter(|folder| folder.is_absolute())
        .map(|folder| folder.join(&file))
        .find(|candidate| executable(candidate))
}

/// Reports whether `path` is a file that the current user may run: on Unix
/// a file with an execute bit set, and elsewhere any file.
fn executable(path: &Path) -> bool {
    let Ok(metadata) = fs::metadata(path) else {
        return false;
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        metadata.is_file() && metadata.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        metadata.is_file()
    }
}

/// Returns the commands that `stdout`, the output of `commands list --json
/// --full`, lists, or `None` when it is not a `<tool>/commands-list/v1`
/// document.
fn listed(stdout: &[u8]) -> Option<Vec<Listed>> {
    let document: CommandsDocument = serde_json::from_slice(stdout).ok()?;
    if !names(&document.schema, &crumbkit::commands::COMMANDS_LIST) {
        return None;
    }
    let commands = document
        .data
        .into_iter()
        .map(|row| Listed {
            path: row.path,
            examples: row
                .examples
                .into_iter()
                .map(|example| example.command)
                .collect(),
        })
        .collect();
    Some(commands)
}

/// Returns the figures that `stdout`, the output of `self figures list
/// --json`, lists, or `None` when it is not a `<tool>/self-figures-list/v1`
/// document.
fn used(stdout: &[u8]) -> Option<Vec<Used>> {
    let document: FiguresDocument = serde_json::from_slice(stdout).ok()?;
    names(&document.schema, &crumbkit_usage::SELF_FIGURES_LIST).then_some(document.data)
}

/// Returns whether `id` is the id of `document` under any component, such
/// as `shelf/commands-list/v1` for crumbkit's `commands-list/v1`. A tool's
/// output gives crumbkit's documents the tool's name as their component
/// (ADR-0079).
pub(crate) fn names<T>(id: &str, document: &Document<T>) -> bool {
    let name = format!("{}/v{}", document.name(), document.version());
    id.split_once('/').is_some_and(|(_, rest)| rest == name)
}
