//! The failures of `tool-skill check` and `tool-skill draft`.

use std::fmt;
use std::io;
use std::path::PathBuf;

use crumbkit::{Code, Failure};

use super::ToolError;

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
