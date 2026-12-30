//! `cargo crumbkit tool-skill draft`, which writes the generated sections of a
//! tool's SKILL.md from its command tree and, given exported usage, its
//! most-used commands (ADR-0194).

use std::fmt;
use std::fs;
use std::io;
use std::path::Path;

use crumbkit::{Document, Listing, Row};
use crumbkit_durable::{Mode, write_atomically};
use schemars::JsonSchema;
use serde::Serialize;

use crate::cargo;
use crate::cli::ToolSkillDraftArgs;
use crate::error::SkillError;
use crate::tool::Tool;
use crate::tool_skill::tree::Tree;

mod render;
mod sections;
mod usage;

#[cfg(test)]
mod tests;

use sections::{Rewrite, Unclosed};
use usage::Usage;

/// The document that `cargo crumbkit tool-skill draft` prints: one row for each
/// generated section of the skill file and what the draft did to it. Its
/// schema is `crates/cargo-crumbkit/schemas/tool-skill-draft-v1.json`.
pub(crate) const TOOL_SKILL_DRAFT: Document<Listing<Drafted, Summary>> = Document::new(
    "crumbkit",
    "tool-skill-draft",
    1,
    "Each generated section of a tool's skill file, and what the draft did to it.",
);

/// The skill file in the binary's package, when `--skill` names none.
const SKILL: &str = "skill/SKILL.md";

/// The oldest crumbkit release whose `commands list` and `schemas list`
/// print what the lists section says by default. A change to the wording
/// in `render::lists`, or to `crumbkit::TEXT_ROWS`, moves this to the first
/// release that behaves as the new wording says, and the test
/// `the_lists_wording_belongs_to_its_oldest_release` holds the two
/// together.
pub(crate) const LISTS_OLDEST: &str = "0.10.0";

/// This cargo-crumbkit's own release, which is the release of the crumbkit
/// it is built with, and the newest whose behaviour the lists section can
/// describe.
const LISTS_NEWEST: &str = env!("CARGO_PKG_VERSION");

/// One generated section of a skill file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Section {
    /// The frontmatter's `description`, from the root's about text.
    Description,
    /// The job table, from the goal headings of the tool's help.
    Jobs,
    /// The most-used commands, from exported usage.
    Usage,
    /// The paragraph about what `commands list` and `schemas list` print.
    Lists,
}

impl Section {
    /// Returns the name that the section's markers use, such as `jobs`.
    const fn name(self) -> &'static str {
        match self {
            Self::Description => "description",
            Self::Jobs => "jobs",
            Self::Usage => "usage",
            Self::Lists => "lists",
        }
    }
}

/// What the draft did to one section.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Status {
    /// `--check` found that a rerun without it would change the section.
    WouldChange,
    /// The draft wrote new text into the section.
    Written,
    /// The section already held the text that the draft would write.
    Unchanged,
    /// The draft had no usage to rank or no `commands list` to describe.
    Kept,
    /// The file has no markers for the section, so the draft leaves it out.
    Unmarked,
}

/// One generated section of the skill file and what the draft did to it.
#[derive(Debug, PartialEq, Eq, Serialize, JsonSchema, Row)]
pub(crate) struct Drafted {
    /// The section's name: description, jobs, usage or lists.
    #[row(column)]
    section: Section,
    /// What the draft did: written, unchanged, would-change under --check, kept without text to write, or unmarked when the file has no markers for the section.
    #[row(column, problem_by = |row: &Self| row.status == Status::WouldChange)]
    status: Status,
}

/// The figures of one draft: the file, the tool and the usage it read.
#[derive(Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub(crate) struct Summary {
    /// The path of the skill file.
    file: String,
    /// The name that the tool's root command runs as.
    tool: String,
    /// Whether the draft only checked the file, under --check, and wrote nothing.
    check: bool,
    /// The usage directory that --usage named, or null without --usage.
    usage: Option<String>,
    /// The runs of the tool that the usage directory holds, each span id once.
    runs: u64,
    /// The runs that the ranking would have ranked but ignored, because they name another tool or a command that the tool no longer has. Runs that print a help page and runs of a root command count in neither.
    ignored: u64,
    /// The non-empty lines of the usage files that are not an exported usage record.
    unreadable: u64,
}

/// Prints one sentence, such as `Drafted skill/SKILL.md for shelf from 12
/// runs, and ignored 1 run of a command that shelf no longer has or of
/// another tool.`
impl fmt::Display for Summary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let verb = if self.check { "Checked" } else { "Drafted" };
        write!(f, "{verb} {} for {}", self.file, self.tool)?;
        match &self.usage {
            None => write!(f, " without usage, so its usage section keeps its text.")?,
            Some(dir) if self.runs == 0 => write!(
                f,
                ", and {dir} holds no runs of {}, so its usage section keeps its text.",
                self.tool
            )?,
            Some(_) if self.ignored == 0 => write!(f, " from {} runs.", self.runs)?,
            Some(_) => write!(
                f,
                " from {} runs, and ignored {} that name a command {} no longer has or another tool.",
                self.runs, self.ignored, self.tool
            )?,
        }
        if self.unreadable > 0 {
            write!(
                f,
                " {} lines of the usage files are not exported usage records.",
                self.unreadable
            )?;
        }
        Ok(())
    }
}

/// The text of the file after the draft, with the row of each section and
/// the figures of the usage.
struct Draft {
    /// The file's text after the draft.
    text: String,
    /// The row of each section.
    rows: Vec<Drafted>,
    /// The runs of the tool in the usage.
    runs: u64,
    /// The runs that the ranking would have ranked but ignored, because
    /// they name another tool or a command that the tool no longer has.
    /// Help pages and runs of a root command count in neither.
    ignored: u64,
}

/// Builds the binary that `--bin` names, as `weigh` does, reads its
/// `commands list --all --json --full` document, and rewrites the generated
/// sections of the skill file that `--skill` names, or of `skill/SKILL.md`
/// in the binary's package. A missing file gets a skeleton. Under `--check`
/// it writes nothing, and each section that a rerun would change reports a
/// problem.
///
/// When the file marks the lists section, it first reads the crumbkit
/// release that the binary's package depends on directly from `cargo
/// metadata`, and refuses a release that the section's wording does not
/// describe: one older than [`LISTS_OLDEST`] or newer than this
/// cargo-crumbkit.
///
/// # Errors
///
/// Returns the [`SkillError`] of a build that fails, of a binary that
/// cannot run or lists no commands, of a skill file or usage file that
/// cannot be read, of a crumbkit release that cannot be found or that the
/// lists section does not describe, of a section marker without its end
/// marker, or of a skill file that cannot be written.
pub(crate) fn draft(args: &ToolSkillDraftArgs) -> Result<Listing<Drafted, Summary>, SkillError> {
    let built = cargo::build(&cargo::program(), &args.bin)?;
    let file = args
        .skill
        .clone()
        .unwrap_or_else(|| built.package.join(SKILL));
    let existing = match fs::read_to_string(&file) {
        Ok(text) => Some(text),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => return Err(SkillError::Unreadable { path: file, error }),
    };
    let usage = match &args.usage {
        Some(dir) => Some(
            usage::read(dir)
                .map_err(|(path, error)| SkillError::UsageUnreadable { path, error })?,
        ),
        None => None,
    };
    let marks_lists = existing.as_deref().is_some_and(|text| {
        !matches!(
            sections::rewrite(text, Section::Lists.name(), ""),
            Ok(Rewrite::Unmarked)
        )
    });
    if marks_lists {
        let found = cargo::crumbkit_version(&cargo::program(), &built.package_id)
            .map_err(|reason| SkillError::VersionUnknown { reason })?;
        described(&found, LISTS_OLDEST, LISTS_NEWEST)?;
    }
    let tool = Tool::new(&built.executable, &std::env::temp_dir())?;
    let document = tool.document()?;
    let tree = Tree::read(&document).map_err(|error| tool.unreadable_commands_list(&error))?;
    let draft = drafted(
        existing.as_deref(),
        &tree,
        usage.as_ref(),
        args.top,
        args.check,
    )
    .map_err(|(section, Unclosed { line })| SkillError::Unclosed {
        path: file.clone(),
        section: section.name(),
        line,
    })?;
    if !args.check && existing.as_deref() != Some(draft.text.as_str()) {
        write(&file, &draft.text)?;
    }
    let summary = Summary {
        file: file.display().to_string(),
        tool: tree.name().to_owned(),
        check: args.check,
        usage: args.usage.as_ref().map(|dir| dir.display().to_string()),
        runs: draft.runs,
        ignored: draft.ignored,
        unreadable: usage.as_ref().map_or(0, |usage| usage.unreadable),
    };
    Ok(Listing::from_all(draft.rows, None)
        .described("sections")
        .summary(summary))
}

/// Returns the draft of `existing`, the skill file's text or `None` when
/// the file is missing, for `tree`, with the `top` most-used commands of
/// `usage`. Under `check` a section that would change reports
/// [`Status::WouldChange`] in place of [`Status::Written`].
///
/// The usage section is drafted when the usage holds at least one ranked
/// command. Otherwise it keeps its text, so a draft without `--usage`
/// leaves the section that an earlier draft with it wrote.
///
/// # Errors
///
/// Returns the section and the line of a start marker without its end
/// marker.
fn drafted(
    existing: Option<&str>,
    tree: &Tree,
    usage: Option<&Usage>,
    top: usize,
    check: bool,
) -> Result<Draft, (Section, Unclosed)> {
    let name = tree.name();
    let all = usage.map_or(&[][..], |usage| usage.runs.as_slice());
    let ours: Vec<usage::Run> = all.iter().filter(|run| run.tool == name).cloned().collect();
    // A run of another tool counts as ignored only where a run of this tool
    // would be ranked, as `usage::rank` decides, so the count means the same
    // for both kinds of ignored run.
    let mut ignored = count(
        all.iter()
            .filter(|run| run.tool != name && !run.help && run.command.is_some())
            .count(),
    );
    let mut ranked = Vec::new();
    for command in usage::rank(&ours) {
        let path = tree.below_root(&command.command);
        match path.as_ref().filter(|path| tree.command(path).is_some()) {
            None => ignored += command.runs,
            Some(path) if !tree.has_subcommands(path) && ranked.len() < top => {
                ranked.push(command);
            }
            Some(_) => {}
        }
    }
    let description = render::description(tree);
    let jobs = render::jobs(tree);
    let most_used = (!ranked.is_empty()).then(|| render::most_used(tree, &ranked));
    let lists = render::lists(tree);
    let changed = if check {
        Status::WouldChange
    } else {
        Status::Written
    };
    let mut rows = Vec::new();
    let text = match existing {
        None => {
            let usage = if most_used.is_some() {
                changed
            } else {
                Status::Kept
            };
            for (section, status) in [
                (Section::Description, changed),
                (Section::Jobs, changed),
                (Section::Usage, usage),
                (Section::Lists, Status::Unmarked),
            ] {
                rows.push(Drafted { section, status });
            }
            render::skeleton(
                tree,
                &description,
                &jobs,
                most_used.as_deref().unwrap_or_default(),
            )
        }
        Some(existing) => {
            let mut text = existing.to_owned();
            for (section, body) in [
                (Section::Description, Some(description)),
                (Section::Jobs, Some(jobs)),
                (Section::Usage, most_used),
                (Section::Lists, lists),
            ] {
                let status = match body {
                    None => Status::Kept,
                    Some(body) => match sections::rewrite(&text, section.name(), &body)
                        .map_err(|unclosed| (section, unclosed))?
                    {
                        Rewrite::Unmarked => Status::Unmarked,
                        Rewrite::Unchanged => Status::Unchanged,
                        Rewrite::Changed(rewritten) => {
                            text = rewritten;
                            changed
                        }
                    },
                };
                rows.push(Drafted { section, status });
            }
            text
        }
    };
    // The sections that would change come first (OUTPUT-3), each group in
    // file order.
    rows.sort_by_key(|row| row.status != Status::WouldChange);
    Ok(Draft {
        text,
        rows,
        runs: count(ours.len()),
        ignored,
    })
}

/// Checks that the lists section's wording describes `found`, the crumbkit
/// release that the tool depends on: it is no older than `oldest` and no
/// newer than `newest`.
///
/// # Errors
///
/// Returns [`SkillError::VersionSkew`] when `found` is outside the range or
/// is no release number.
fn described(found: &str, oldest: &'static str, newest: &'static str) -> Result<(), SkillError> {
    let inside = match (release(found), release(oldest), release(newest)) {
        (Some(found), Some(oldest), Some(newest)) => oldest <= found && found <= newest,
        _ => false,
    };
    if inside {
        Ok(())
    } else {
        Err(SkillError::VersionSkew {
            found: found.to_owned(),
            oldest,
            newest,
        })
    }
}

/// Returns the major, minor and patch numbers of `version`, such as
/// `0.10.0`, or `None` when it does not start with three numbers.
//
// RUST-10: a pre-release or build suffix, such as `-rc.1` in
// `0.11.0-rc.1`, is ignored, so a pre-release counts as its release. The
// semver crate would order pre-releases; the guard needs only whole
// releases, because crumbkit publishes no pre-releases.
fn release(version: &str) -> Option<(u64, u64, u64)> {
    let core = version.split(['-', '+']).next()?;
    let mut numbers = core.split('.').map(|part| part.parse::<u64>().ok());
    let triple = (numbers.next()??, numbers.next()??, numbers.next()??);
    numbers.next().is_none().then_some(triple)
}

/// Returns `n` as a `u64`. A `usize` always fits in a `u64` on the 32-bit
/// and 64-bit platforms that Rust supports, so the conversion never
/// saturates.
fn count(n: usize) -> u64 {
    u64::try_from(n).unwrap_or(u64::MAX)
}

/// Writes `text` to `file`, after creating the directory that holds it.
///
/// # Errors
///
/// Returns [`SkillError::WriteFailed`] when the directory or the file
/// cannot be written.
fn write(file: &Path, text: &str) -> Result<(), SkillError> {
    let failed = |error| SkillError::WriteFailed {
        path: file.to_path_buf(),
        error,
    };
    if let Some(dir) = file.parent().filter(|dir| !dir.as_os_str().is_empty()) {
        #[expect(
            clippy::disallowed_methods,
            reason = "skill draft owns the skill file, and creates its directory"
        )]
        fs::create_dir_all(dir).map_err(failed)?;
    }
    write_atomically(file, text.as_bytes(), Mode::Umask).map_err(|error| failed(error.into()))
}
