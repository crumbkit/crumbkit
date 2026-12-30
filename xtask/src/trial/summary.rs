//! The release trial's summary: what each command printed with each build,
//! the line diff of two screens and the Markdown that the run summary shows.

use std::fmt::{self, Write as _};

use super::{APP, BIN, COMMANDS};

#[cfg(test)]
mod tests;

/// What one command printed with one build.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Screen {
    /// The exit code, or `None` when a signal ended the command.
    pub(crate) code: Option<i32>,
    /// Standard output, then standard error under a `[stderr]` line when
    /// the command wrote to it.
    pub(crate) output: String,
}

/// One build of the trial app and its screens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Side {
    /// The crumbkit version that the build pinned.
    pub(crate) version: String,
    /// One screen per command in [`COMMANDS`], or the end of cargo's
    /// output when the build failed.
    pub(crate) screens: Result<Vec<Screen>, String>,
}

/// The whole trial: the app built against the published crumbkit and
/// against the candidate in this checkout.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Trial {
    /// The build pinned to the last published crumbkit.
    pub(crate) published: Side,
    /// The build against this checkout.
    pub(crate) candidate: Side,
    /// Whether the candidate is a breaking release after the published one.
    pub(crate) breaking: bool,
}

impl Trial {
    /// Returns whether the check passes. It fails only when the candidate
    /// build fails and the published build succeeds; a changed screen
    /// passes, and so does a void trial, whose published build failed.
    pub(crate) fn passes(&self) -> bool {
        self.candidate.screens.is_ok() || self.published.screens.is_err()
    }

    /// Returns the commands whose screen differs between the two builds,
    /// as the command line that a person types.
    pub(crate) fn changed(&self) -> Vec<String> {
        let (Ok(old), Ok(new)) = (&self.published.screens, &self.candidate.screens) else {
            return Vec::new();
        };
        COMMANDS
            .iter()
            .zip(old.iter().zip(new))
            .filter(|(_, (old, new))| old != new)
            .map(|(args, _)| command_line(args))
            .collect()
    }

    /// Returns the summary's first line, which says what a person does.
    fn verdict(&self) -> String {
        let (last, candidate) = (&self.published.version, &self.candidate.version);
        match (&self.published.screens, &self.candidate.screens) {
            (Err(_), _) => format!(
                "{BIN} does not build against the published crumbkit {last}, so this trial is \
                 void and the release may merge."
            ),
            (Ok(_), Err(_)) if self.breaking => format!(
                "{BIN} does not build against the candidate crumbkit {candidate}. {candidate} is \
                 a breaking release after {last}, so a failed build is expected."
            ),
            (Ok(_), Err(_)) => format!(
                "{BIN} does not build against the candidate crumbkit {candidate}, which is not a \
                 breaking release after {last}. Fix this on main before the release merges."
            ),
            (Ok(_), Ok(_)) => {
                let changed = self.changed();
                if changed.is_empty() {
                    format!(
                        "{BIN} builds against the published crumbkit {last} and the candidate \
                         {candidate}, and its default screens are the same."
                    )
                } else {
                    format!(
                        "{BIN} builds against the published crumbkit {last} and the candidate \
                         {candidate}, and {} of {} default screens differ: {}. Check that the \
                         candidate's changelog section describes each change.",
                        changed.len(),
                        COMMANDS.len(),
                        changed.join(", ")
                    )
                }
            }
        }
    }
}

/// Returns the command line for `args`, such as `trew commands list`.
fn command_line(args: &[&str]) -> String {
    std::iter::once(BIN)
        .chain(args.iter().copied())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Returns a code fence longer than any run of backticks in `text`, so the
/// text cannot close it.
fn fence(text: &str) -> String {
    let longest = text.split(|c| c != '`').map(str::len).max().unwrap_or(0);
    "`".repeat(longest.max(2) + 1)
}

/// The most lines times lines that [`diff`] compares line by line. Larger
/// outputs are shown whole, old then new.
const DIFF_CELLS: usize = 4_000_000;

/// Returns a line diff of `old` and `new`: each line starts with `-` when
/// only `old` has it, `+` when only `new` has it and a space when both do.
///
/// The diff is a longest-common-subsequence table of every pair of lines,
/// which suits screens of a few hundred lines. Past [`DIFF_CELLS`] pairs it
/// shows both outputs whole; a crate such as `similar` replaces it if the
/// trial ever compares longer outputs.
pub(crate) fn diff(old: &str, new: &str) -> String {
    let old: Vec<&str> = old.lines().collect();
    let new: Vec<&str> = new.lines().collect();
    let mut out = String::new();
    // Writing to a String cannot fail, so each write's result is dropped.
    if old.len().saturating_mul(new.len()) > DIFF_CELLS {
        for line in &old {
            let _ = writeln!(out, "-{line}");
        }
        for line in &new {
            let _ = writeln!(out, "+{line}");
        }
        return out;
    }
    let width = new.len() + 1;
    // common[i * width + j] is the length of the longest common
    // subsequence of old[i..] and new[j..].
    let mut common = vec![0_usize; (old.len() + 1) * width];
    for (i, old_line) in old.iter().enumerate().rev() {
        for (j, new_line) in new.iter().enumerate().rev() {
            common[i * width + j] = if old_line == new_line {
                common[(i + 1) * width + j + 1] + 1
            } else {
                common[(i + 1) * width + j].max(common[i * width + j + 1])
            };
        }
    }
    let (mut i, mut j) = (0, 0);
    while i < old.len() || j < new.len() {
        if i < old.len() && j < new.len() && old[i] == new[j] {
            let _ = writeln!(out, " {}", old[i]);
            i += 1;
            j += 1;
        } else if i < old.len()
            && (j == new.len() || common[(i + 1) * width + j] >= common[i * width + j + 1])
        {
            // On a tie the removed line comes first, as in a unified diff.
            let _ = writeln!(out, "-{}", old[i]);
            i += 1;
        } else {
            let _ = writeln!(out, "+{}", new[j]);
            j += 1;
        }
    }
    out
}

/// Writes `text` in a fenced block of the language `language`.
fn block(f: &mut fmt::Formatter<'_>, language: &str, text: &str) -> fmt::Result {
    let fence = fence(text);
    writeln!(f, "{fence}{language}")?;
    write!(f, "{text}")?;
    if !text.is_empty() && !text.ends_with('\n') {
        writeln!(f)?;
    }
    writeln!(f, "{fence}")
}

/// Writes a failed build's section: the end of cargo's output.
fn failed_build(
    f: &mut fmt::Formatter<'_>,
    title: &str,
    version: &str,
    cargo: &str,
) -> fmt::Result {
    writeln!(f)?;
    writeln!(
        f,
        "## The build against the {title} crumbkit {version} failed"
    )?;
    writeln!(f)?;
    block(f, "text", cargo)
}

/// Returns an exit code as the summary prints it.
fn code(code: Option<i32>) -> String {
    code.map_or_else(|| "a signal".to_owned(), |code| code.to_string())
}

impl fmt::Display for Trial {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "# Release trial in {APP}")?;
        writeln!(f)?;
        writeln!(f, "{}", self.verdict())?;
        if let Err(cargo) = &self.published.screens {
            failed_build(f, "published", &self.published.version, cargo)?;
        }
        if let Err(cargo) = &self.candidate.screens {
            failed_build(f, "candidate", &self.candidate.version, cargo)?;
        }
        let (Ok(old), Ok(new)) = (&self.published.screens, &self.candidate.screens) else {
            return Ok(());
        };
        for (args, (old, new)) in COMMANDS.iter().zip(old.iter().zip(new)) {
            writeln!(f)?;
            writeln!(f, "## `{}`", command_line(args))?;
            writeln!(f)?;
            if old == new {
                writeln!(
                    f,
                    "The same with both builds; it exits with {}.",
                    code(old.code)
                )?;
                writeln!(f)?;
                block(f, "text", &old.output)?;
                continue;
            }
            if old.code == new.code {
                writeln!(
                    f,
                    "Changed; it exits with {} with both builds.",
                    code(old.code)
                )?;
            } else {
                writeln!(
                    f,
                    "Changed; it exits with {} with the published crumbkit and {} with the candidate.",
                    code(old.code),
                    code(new.code)
                )?;
            }
            writeln!(f)?;
            block(f, "diff", &diff(&old.output, &new.output))?;
        }
        Ok(())
    }
}
