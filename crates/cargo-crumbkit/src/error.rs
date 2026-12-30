//! The failures of `cargo crumbkit weigh`, `cargo crumbkit docs`,
//! `cargo crumbkit tool-skill check` and `cargo crumbkit tool-skill draft`, and the failures of building and running a
//! tool's binary that they share.

use std::fmt;
use std::io;
use std::path::PathBuf;

use crumbkit::{Code, Failure, Program, Recovery, Then};
use crumbkit_markdown::RenderError;

#[cfg(test)]
mod tests;

/// The code of a failure whose cargo cannot start.
const CARGO_UNAVAILABLE: Code<'static> = Code::from_spelling("crumbkit::tool::cargo_unavailable");

/// The code of a failure whose `cargo build` exits with a failure.
const BUILD_FAILED: Code<'static> = Code::from_spelling("crumbkit::tool::build_failed");

/// The code of a failure whose `cargo build` runs past its deadline.
const BUILD_TIMED_OUT: Code<'static> = Code::from_spelling("crumbkit::tool::build_timed_out");

/// The code of a failure whose `cargo build` prints more build messages
/// than its limit.
const BUILD_OUTPUT_LIMIT: Code<'static> = Code::from_spelling("crumbkit::tool::build_output_limit");

/// The code of a failure whose run of the tool passes its deadline.
const RUN_TIMED_OUT: Code<'static> = Code::from_spelling("crumbkit::tool::run_timed_out");

/// The code of a failure whose run of the tool prints more than its limit.
const RUN_OUTPUT_LIMIT: Code<'static> = Code::from_spelling("crumbkit::tool::run_output_limit");

/// The code of a failure whose build names no executable for the binary.
const NO_BINARY: Code<'static> = Code::from_spelling("crumbkit::tool::no_binary");

/// The code of a failure whose temporary XDG directories cannot be created.
const NO_TEMP_DIR: Code<'static> = Code::from_spelling("crumbkit::tool::no_temp_dir");

/// The code of a failure whose tool binary cannot start.
const TOOL_UNAVAILABLE: Code<'static> = Code::from_spelling("crumbkit::tool::tool_unavailable");

/// The code of a failure whose installed tool is not on `PATH`.
const NOT_INSTALLED: Code<'static> = Code::from_spelling("crumbkit::tool::not_installed");

/// The code of a failure whose tool prints no `commands list` document.
const NO_COMMANDS_LIST: Code<'static> = Code::from_spelling("crumbkit::tool::no_commands_list");

/// The code of a failure whose tool's `commands list` prints a document
/// that the reader refuses.
const COMMANDS_LIST_REFUSED: Code<'static> =
    Code::from_spelling("crumbkit::tool::commands_list_refused");

/// The code of a failure whose tool fails to print a help page.
const HELP_FAILED: Code<'static> = Code::from_spelling("crumbkit::weight::help_failed");

/// The code of a failure whose golden file exists but cannot be read.
const GOLDEN_UNREADABLE: Code<'static> = Code::from_spelling("crumbkit::weight::golden_unreadable");

/// The code of a failure whose tool prints no `self figures list` document.
const NO_USAGE_FIGURES: Code<'static> = Code::from_spelling("crumbkit::weight::no_usage_figures");

/// The code of a failure whose usage log cannot be found, because the XDG
/// state directory cannot be found.
const NO_STATE_DIR: Code<'static> = Code::from_spelling("crumbkit::weight::no_state_dir");

/// The code of a failure whose `commands list` document cannot become a
/// reference.
const UNRENDERABLE: Code<'static> = Code::from_spelling("crumbkit::docs::unrenderable");

/// The code of a failure whose reference file cannot be written.
const WRITE_FAILED: Code<'static> = Code::from_spelling("crumbkit::docs::write_failed");

/// The code of a failure whose skill file cannot be read.
const SKILL_UNREADABLE: Code<'static> = Code::from_spelling("crumbkit::skill::unreadable");

/// The code of a failure whose two tools both read the command lines that
/// start with one name.
const SHARED_ROOT: Code<'static> = Code::from_spelling("crumbkit::skill::shared_root");

/// The code of a failure whose tool depends on a crumbkit release that the
/// draft's lists section does not describe.
const VERSION_SKEW: Code<'static> = Code::from_spelling("crumbkit::skill::version_skew");

/// The code of a failure whose tool's crumbkit release cannot be found.
const VERSION_UNKNOWN: Code<'static> = Code::from_spelling("crumbkit::skill::version_unknown");

/// The code of a failure whose skill file has a section marker without its
/// end marker.
const UNCLOSED_SECTION: Code<'static> = Code::from_spelling("crumbkit::skill::unclosed_section");

/// The code of a failure whose skill file cannot be written.
const SKILL_WRITE_FAILED: Code<'static> = Code::from_spelling("crumbkit::skill::write_failed");

/// The code of a failure whose usage directory or one of its files cannot
/// be read.
const USAGE_UNREADABLE: Code<'static> = Code::from_spelling("crumbkit::usage::unreadable");

/// The program that builds the tool's binary, which the next step of a
/// failed build runs to show cargo's own output.
const CARGO: Program = Program::new("cargo");

/// A failure to build a tool's binary or to run it for its command tree,
/// which `weigh` and `docs` share. A failed build's next step runs cargo
/// again to show its own output. Each other failure's next step is advice,
/// because each one needs a change outside cargo crumbkit: to cargo, to
/// the workspace or to the tool.
#[derive(Debug, Failure)]
pub(crate) enum ToolError {
    /// cargo cannot start.
    #[failure(
        code = CARGO_UNAVAILABLE,
        hint = "run cargo crumbkit through cargo, which sets CARGO to its own path",
    )]
    CargoUnavailable {
        /// The cargo program that cargo crumbkit ran.
        cargo: String,
        /// Why it cannot start.
        error: io::Error,
    },
    /// `cargo build` exits with a failure.
    #[failure(
        code = BUILD_FAILED,
        recovery = Recovery::program(CARGO, ["build", "--workspace", "--bin", bin.as_str()]),
    )]
    BuildFailed {
        /// The name of the binary that cargo crumbkit builds.
        bin: String,
        /// How cargo exited, such as `exit status: 101`.
        status: String,
    },
    /// `cargo build` ran past its deadline and was stopped.
    #[failure(
        code = BUILD_TIMED_OUT,
        recovery = Recovery::after(
            "check that no other cargo process holds the build directory's lock, and let one build of the binary finish",
            Then::Retry,
        ),
    )]
    BuildTimedOut {
        /// The name of the binary that cargo crumbkit builds.
        bin: String,
        /// The deadline in seconds, such as `3600`.
        seconds: String,
    },
    /// `cargo build` printed more build messages than its limit and was
    /// stopped.
    #[failure(
        code = BUILD_OUTPUT_LIMIT,
        no_next_step = "cargo crumbkit's limit on build messages is fixed, and only a change to cargo crumbkit raises it",
    )]
    BuildOutputLimit {
        /// The name of the binary that cargo crumbkit builds.
        bin: String,
        /// The limit in bytes.
        limit: usize,
    },
    /// A run of the tool passed its deadline and was stopped.
    #[failure(
        code = RUN_TIMED_OUT,
        recovery = Recovery::after(
            "make the tool answer this command without waiting for input, the network or a lock",
            Then::Retry,
        ),
    )]
    RunTimedOut {
        /// The command line that cargo crumbkit ran, such as `shelf -h`.
        line: String,
        /// The deadline in seconds, such as `60`.
        seconds: String,
    },
    /// A run of the tool printed more than its limit and was stopped.
    #[failure(
        code = RUN_OUTPUT_LIMIT,
        recovery = Recovery::after("make the tool print less for this command", Then::Retry),
    )]
    RunOutputLimit {
        /// The command line that cargo crumbkit ran, such as `shelf -h`.
        line: String,
        /// The limit in bytes.
        limit: usize,
    },
    /// cargo's build messages name no executable for the binary.
    #[failure(
        code = NO_BINARY,
        recovery = Recovery::program(
            CARGO,
            ["build", "--workspace", "--bin", bin.as_str(), "--message-format", "json"],
        ),
    )]
    NoBinary {
        /// The name of the binary that cargo crumbkit builds.
        bin: String,
    },
    /// The temporary XDG directories cannot be created.
    #[failure(
        code = NO_TEMP_DIR,
        hint = "make the system's temporary directory writable, or set TMPDIR to one that is",
    )]
    NoTempDir {
        /// Why they cannot be created.
        error: io::Error,
    },
    /// The tool's binary cannot start.
    #[failure(
        code = TOOL_UNAVAILABLE,
        hint = "check that the binary runs on this machine",
    )]
    ToolUnavailable {
        /// The path of the binary.
        binary: PathBuf,
        /// Why it cannot start.
        error: io::Error,
    },
    /// The tool's `commands list --all --json --full` exits with a
    /// failure, such as for a tool that does not mount `commands list`.
    #[failure(
        code = NO_COMMANDS_LIST,
        hint = "add a `commands list` command at the tool's root that takes crumbkit::commands::CommandsList, as the crumbkit::commands module shows",
    )]
    NoCommandsList {
        /// The command line that cargo crumbkit ran, such as
        /// `shelf commands list --all --json --full`.
        line: String,
    },
    /// The tool's `commands list --all --json --full` succeeds, but the
    /// reader refuses what it prints, such as one page of a longer listing.
    #[failure(
        code = COMMANDS_LIST_REFUSED,
        hint = "run `{line}` to see the document, and make the tool's `commands list` print every command in one document of its own component, as the cause says",
    )]
    CommandsListRefused {
        /// The command line that cargo crumbkit ran, such as
        /// `shelf commands list --all --json --full`.
        line: String,
        /// Why the reader refused the output, such as `the document holds
        /// no command`.
        reason: String,
    },
    /// No folder of `PATH` holds an executable file of the name that
    /// `--installed` gives.
    #[failure(
        code = NOT_INSTALLED,
        hint = "install {name}, or add the folder that holds it to PATH",
    )]
    NotInstalled {
        /// The name that `--installed` gives, such as `shelf`.
        name: String,
    },
}

/// Prints what failed, such as ``` `cargo build --workspace --bin shelf`
/// exited with exit status: 101 ```.
impl fmt::Display for ToolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CargoUnavailable { cargo, .. } => write!(f, "cargo cannot start as `{cargo}`"),
            Self::BuildFailed { bin, status } => {
                write!(
                    f,
                    "`cargo build --workspace --bin {bin}` exited with {status}"
                )
            }
            Self::BuildTimedOut { bin, seconds } => write!(
                f,
                "`cargo build --workspace --bin {bin}` ran longer than {seconds} seconds, so cargo crumbkit stopped it"
            ),
            Self::BuildOutputLimit { bin, limit } => write!(
                f,
                "`cargo build --workspace --bin {bin}` printed more than {limit} bytes of build messages, so cargo crumbkit stopped it"
            ),
            Self::RunTimedOut { line, seconds } => write!(
                f,
                "`{line}` ran longer than {seconds} seconds, so cargo crumbkit stopped it"
            ),
            Self::RunOutputLimit { line, limit } => write!(
                f,
                "`{line}` printed more than {limit} bytes to standard output, so cargo crumbkit stopped it"
            ),
            Self::NoBinary { bin } => write!(f, "cargo built no executable for the binary {bin}"),
            Self::NoTempDir { .. } => {
                f.write_str("the temporary XDG directories for the tool's runs cannot be created")
            }
            Self::ToolUnavailable { binary, .. } => {
                write!(f, "the binary {} cannot start", binary.display())
            }
            Self::NoCommandsList { line } => write!(
                f,
                "`{line}` prints no commands-list/v1 document, so the tool's commands cannot be read"
            ),
            Self::CommandsListRefused { line, reason } => write!(
                f,
                "`{line}` prints no whole commands-list/v1 document, so the tool's commands cannot be read: {reason}"
            ),
            Self::NotInstalled { name } => write!(f, "no program called `{name}` is on PATH"),
        }
    }
}

/// A failure caused by an I/O error has that error as its source, which
/// prints as the failure's cause.
impl std::error::Error for ToolError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::CargoUnavailable { error, .. }
            | Self::NoTempDir { error }
            | Self::ToolUnavailable { error, .. } => Some(error),
            Self::BuildFailed { .. }
            | Self::BuildTimedOut { .. }
            | Self::BuildOutputLimit { .. }
            | Self::RunTimedOut { .. }
            | Self::RunOutputLimit { .. }
            | Self::NoBinary { .. }
            | Self::NoCommandsList { .. }
            | Self::CommandsListRefused { .. }
            | Self::NotInstalled { .. } => None,
        }
    }
}

/// A failure of `cargo crumbkit weigh`. Each failure's next step is
/// advice, because each one needs a change outside cargo crumbkit: to the
/// workspace or to the tool.
#[derive(Debug, Failure)]
pub(crate) enum WeighError {
    /// The binary cannot be built or run for its command tree.
    #[failure(forward)]
    Tool(ToolError),
    /// The tool's run for a help page exits with a failure.
    #[failure(code = HELP_FAILED, hint = "run `{line}` to see the failure")]
    HelpFailed {
        /// The command line that `weigh` ran, such as `shelf books -h`.
        line: String,
        /// How the tool exited, such as `exit status: 2`.
        status: String,
    },
    /// A golden file exists but cannot be read.
    #[failure(
        code = GOLDEN_UNREADABLE,
        hint = "make the golden directory readable, or pass --goldens another directory",
    )]
    GoldenUnreadable {
        /// The path of the golden file.
        path: PathBuf,
        /// Why it cannot be read.
        error: io::Error,
    },
    /// The tool's `self figures list --all --json --log <FILE>` prints no
    /// `<tool>/self-figures-list/v1` document.
    #[failure(
        code = NO_USAGE_FIGURES,
        hint = "run `{line}` to see the failure; a tool needs a `self figures list` command that takes crumbkit_usage::SelfFigures, as shelf's shows",
    )]
    NoUsageFigures {
        /// The command line that `weigh` ran, such as
        /// `shelf self figures list --all --json --log usage.jsonl`.
        line: String,
    },
    /// `--usage` names no log, and neither `XDG_STATE_HOME` nor `HOME`
    /// gives the state directory that holds the tool's own log. Windows
    /// always has `%LOCALAPPDATA%`, so this happens only on Unix.
    #[failure(
        code = NO_STATE_DIR,
        hint = "set HOME or XDG_STATE_HOME, or pass --log the usage log",
    )]
    NoStateDir,
}

/// `weigh` returns a failure to build or run the tool as its own.
impl From<ToolError> for WeighError {
    fn from(error: ToolError) -> Self {
        Self::Tool(error)
    }
}

/// Prints what failed, such as `` `shelf books -h` exited with exit status:
/// 2 ``.
impl fmt::Display for WeighError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Tool(error) => error.fmt(f),
            Self::HelpFailed { line, status } => write!(f, "`{line}` exited with {status}"),
            Self::GoldenUnreadable { path, .. } => {
                write!(f, "the golden file {} cannot be read", path.display())
            }
            Self::NoUsageFigures { line } => write!(
                f,
                "`{line}` prints no self-figures-list/v1 document, so the usage figures cannot be read"
            ),
            Self::NoStateDir => f.write_str(
                "the usage log cannot be found, because the XDG state directory cannot be found",
            ),
        }
    }
}

/// A failure caused by an I/O error has that error as its source, which
/// prints as the failure's cause.
impl std::error::Error for WeighError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Tool(error) => error.source(),
            Self::GoldenUnreadable { error, .. } => Some(error),
            Self::HelpFailed { .. } | Self::NoUsageFigures { .. } | Self::NoStateDir => None,
        }
    }
}

/// A failure of `cargo crumbkit docs`. Each failure's next step is advice,
/// because each one needs a change outside cargo crumbkit: to the tool or
/// to the file system.
#[derive(Debug, Failure)]
pub(crate) enum DocsError {
    /// The binary cannot be built or run for its command tree.
    #[failure(forward)]
    Tool(ToolError),
    /// The tool's `commands list` document cannot become a reference.
    #[failure(
        code = UNRENDERABLE,
        hint = "run `{line}` to see the document, and change the tool's help as the cause says",
    )]
    Unrenderable {
        /// The command line that `docs` ran, such as
        /// `shelf commands list --all --json --full`.
        line: String,
        /// Why crumbkit-markdown cannot write the reference.
        error: RenderError,
    },
    /// The reference file cannot be written.
    #[failure(
        code = WRITE_FAILED,
        hint = "make the file's directory writable, or pass --out another file",
    )]
    WriteFailed {
        /// The path of the file.
        path: PathBuf,
        /// Why it cannot be written.
        error: io::Error,
    },
}

/// `docs` returns a failure to build or run the tool as its own.
impl From<ToolError> for DocsError {
    fn from(error: ToolError) -> Self {
        Self::Tool(error)
    }
}

/// Prints what failed, such as `the reference cannot be written to
/// docs/commands.md`.
impl fmt::Display for DocsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Tool(error) => error.fmt(f),
            Self::Unrenderable { line, .. } => write!(
                f,
                "the reference cannot be written from the document that `{line}` prints"
            ),
            Self::WriteFailed { path, .. } => {
                write!(f, "the reference cannot be written to {}", path.display())
            }
        }
    }
}

/// The reason that crumbkit-markdown gives, or the I/O error, is the
/// failure's source, which prints as its cause.
impl std::error::Error for DocsError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Tool(error) => error.source(),
            Self::Unrenderable { error, .. } => Some(error),
            Self::WriteFailed { error, .. } => Some(error),
        }
    }
}

/// A failure of `cargo crumbkit tool-skill check` or `cargo crumbkit
/// tool-skill draft`. Each failure's next step is
/// advice, because each one needs a change outside cargo crumbkit: to the
/// workspace, to the tool or to the file system.
#[derive(Debug, Failure)]
pub(crate) enum SkillError {
    /// The binary cannot be built or run for its command tree.
    #[failure(forward)]
    Tool(ToolError),
    /// The skill file cannot be read.
    #[failure(
        code = SKILL_UNREADABLE,
        hint = "make the file readable, or pass --skill another file",
    )]
    Unreadable {
        /// The path of the file.
        path: PathBuf,
        /// Why it cannot be read.
        error: io::Error,
    },
    /// A section's start marker has no end marker after it.
    #[failure(
        code = UNCLOSED_SECTION,
        hint = "add the line <!-- /crumbkit:generated {section} --> where the section ends",
    )]
    Unclosed {
        /// The path of the skill file.
        path: PathBuf,
        /// The section's name, such as `jobs`.
        section: &'static str,
        /// The line of the start marker, counted from 1.
        line: usize,
    },
    /// The skill file cannot be written.
    #[failure(
        code = SKILL_WRITE_FAILED,
        hint = "make the file's directory writable, or pass --skill another file",
    )]
    WriteFailed {
        /// The path of the file.
        path: PathBuf,
        /// Why it cannot be written.
        error: io::Error,
    },
    /// The usage directory or one of its files cannot be read.
    #[failure(
        code = USAGE_UNREADABLE,
        hint = "make the path readable, or pass --usage another directory",
    )]
    UsageUnreadable {
        /// The path of the directory or file.
        path: PathBuf,
        /// Why it cannot be read.
        error: io::Error,
    },
    /// The skill file marks the lists section, and the tool depends on a
    /// crumbkit release older than the oldest that the section's wording
    /// describes or newer than cargo-crumbkit itself.
    #[failure(
        code = VERSION_SKEW,
        hint = "install the cargo-crumbkit release that matches crumbkit {found}, or move the tool to a crumbkit release from {oldest} to {newest}",
    )]
    VersionSkew {
        /// The crumbkit release that the tool depends on.
        found: String,
        /// The oldest crumbkit release that the wording describes.
        oldest: &'static str,
        /// This cargo-crumbkit's own release, the newest it describes.
        newest: &'static str,
    },
    /// The skill file marks the lists section, and cargo crumbkit cannot
    /// find the crumbkit release that the tool depends on.
    #[failure(
        code = VERSION_UNKNOWN,
        hint = "run cargo metadata --format-version 1 in the workspace, and give the binary's package a direct dependency on crumbkit",
    )]
    VersionUnknown {
        /// Why the release cannot be found.
        reason: String,
    },
    /// Two tools that `--installed` names both read the command lines that
    /// start with one name, so a line could not say which tool it runs.
    #[failure(
        code = SHARED_ROOT,
        hint = "pass --installed for only one of {first} and {second}",
    )]
    SharedRoot {
        /// The first word of the command lines that both tools read, such
        /// as `shelf`.
        root: String,
        /// The name of the first of the two tools.
        first: String,
        /// The name of the second of the two tools.
        second: String,
    },
}

/// `tool-skill check` returns a failure to build or run the tool as its own.
impl From<ToolError> for SkillError {
    fn from(error: ToolError) -> Self {
        Self::Tool(error)
    }
}

/// Prints what failed, such as `the skill file skill/SKILL.md cannot be
/// read`.
impl fmt::Display for SkillError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Tool(error) => error.fmt(f),
            Self::Unreadable { path, .. } => {
                write!(f, "the skill file {} cannot be read", path.display())
            }
            Self::Unclosed {
                path,
                section,
                line,
            } => write!(
                f,
                "the {section} section that starts on line {line} of {} has no end marker",
                path.display()
            ),
            Self::WriteFailed { path, .. } => {
                write!(f, "the skill file {} cannot be written", path.display())
            }
            Self::UsageUnreadable { path, .. } => {
                write!(f, "the usage at {} cannot be read", path.display())
            }
            Self::SharedRoot {
                root,
                first,
                second,
            } => write!(
                f,
                "the tools {first} and {second} both read command lines that start with `{root}`"
            ),
            Self::VersionSkew {
                found,
                oldest,
                newest,
            } => write!(
                f,
                "the tool depends on crumbkit {found}, and the lists section describes crumbkit {oldest} to {newest}"
            ),
            Self::VersionUnknown { reason } => write!(
                f,
                "cargo crumbkit cannot find the crumbkit release that the tool depends on: {reason}"
            ),
        }
    }
}

/// The I/O error is the failure's source, which prints as its cause.
impl std::error::Error for SkillError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Tool(error) => error.source(),
            Self::Unreadable { error, .. }
            | Self::WriteFailed { error, .. }
            | Self::UsageUnreadable { error, .. } => Some(error),
            Self::Unclosed { .. }
            | Self::SharedRoot { .. }
            | Self::VersionSkew { .. }
            | Self::VersionUnknown { .. } => None,
        }
    }
}
