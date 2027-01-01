//! The shells that `completion print` serves and how the shell is chosen.

use std::ffi::{OsStr, OsString};
use std::fmt;
use std::path::Path;

use clap::ValueEnum;
use serde::{Serialize, Serializer};

use crate::{Code, Failure, Recovery, codes};

/// A shell that `clap_complete` writes a registration script for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub(crate) enum Shell {
    Bash,
    Elvish,
    Fish,
    Powershell,
    Zsh,
}

impl Shell {
    /// Returns the shell's name as `--shell` takes it and `clap_complete`
    /// names it, such as `fish`.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Bash => "bash",
            Self::Elvish => "elvish",
            Self::Fish => "fish",
            Self::Powershell => "powershell",
            Self::Zsh => "zsh",
        }
    }
}

impl fmt::Display for Shell {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl Serialize for Shell {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.name())
    }
}

/// Returns the shell that a run serves: the one that `--shell` names, or
/// the one whose file stem `SHELL` holds, such as `zsh` for `/bin/zsh`.
pub(crate) fn chosen(
    flag: Option<Shell>,
    variable: Option<&OsString>,
) -> Result<Shell, ShellError> {
    if let Some(shell) = flag {
        return Ok(shell);
    }
    let variable = variable
        .filter(|value| !value.is_empty())
        .ok_or(ShellError::Unset)?;
    let name = Path::new(variable)
        .file_stem()
        .unwrap_or(OsStr::new(""))
        .to_string_lossy();
    Shell::from_str(&name, false).map_err(|_| ShellError::Unknown {
        name: name.into_owned(),
    })
}

/// A shell that completion cannot serve.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ShellError {
    /// No `--shell` was given and `SHELL` is unset or empty.
    Unset,
    /// `SHELL` names a shell that `clap_complete` does not know.
    Unknown { name: String },
}

impl fmt::Display for ShellError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unset => {
                f.write_str("SHELL is unset, so completion cannot tell which shell to serve")
            }
            Self::Unknown { name } => {
                write!(f, "SHELL names {name}, which completion does not serve")
            }
        }
    }
}

impl std::error::Error for ShellError {}

impl Failure for ShellError {
    fn code(&self) -> Code<'_> {
        match self {
            Self::Unset => codes::SHELL_UNSET,
            Self::Unknown { .. } => codes::SHELL_UNKNOWN,
        }
    }

    fn recovery(&self) -> Recovery {
        Recovery::hint("name the shell with --shell: bash, elvish, fish, powershell or zsh")
    }
}
