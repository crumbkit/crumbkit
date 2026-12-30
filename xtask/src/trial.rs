//! The release trial's decisions (ADR-0317): the published crates of the
//! workspace, the rewrite of a trial app's crumbkit requirements, the
//! `[patch.crates-io]` table that points them at this checkout, and the
//! summary that compares the app's default screens under the published
//! crumbkit and under the candidate.
//!
//! [`run`] clones the trial app, builds it twice and runs its commands;
//! every function here is pure.

use std::fmt;
use std::path::PathBuf;

pub(crate) mod run;
#[cfg(test)]
mod tests;

/// The trial app's repository, which the trial clones anonymously.
pub(crate) const APP: &str = "crumbkit/trew";

/// The trial app's binary, which `cargo build --bin` builds.
pub(crate) const BIN: &str = "trew";

/// The arguments of each command that the trial runs with both builds:
/// the bare command, `commands list`, `schemas list` and `report`. These
/// print the default screens that a crumbkit release most often changes.
pub(crate) const COMMANDS: [&[&str]; 4] = [
    &[],
    &["commands", "list"],
    &["schemas", "list"],
    &["report"],
];

/// The dependency tables of a manifest, as the last part of their header.
const DEPENDENCY_TABLES: [&str; 3] = ["dependencies", "dev-dependencies", "build-dependencies"];

/// A published crate of the crumbkit workspace.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Crate {
    /// The package name, such as `crumbkit-codes`.
    pub(crate) name: String,
    /// The package's folder in this checkout, which the patch points at.
    pub(crate) dir: PathBuf,
}

/// Parses a manifest's text into a TOML table, naming `file` in the error.
fn table(file: &str, text: &str) -> Result<toml::Table, String> {
    toml::from_str(text).map_err(|error| format!("{file}: {error}"))
}

/// Returns the member folders that the workspace manifest `root` lists.
///
/// A member that holds a glob is refused: crumbkit lists every member by
/// its folder, and the trial does not expand globs as cargo does.
pub(crate) fn members(root: &str) -> Result<Vec<String>, String> {
    let manifest = table("Cargo.toml", root)?;
    let members = manifest
        .get("workspace")
        .and_then(|workspace| workspace.get("members"))
        .and_then(toml::Value::as_array)
        .ok_or_else(|| "Cargo.toml has no [workspace] members list".to_owned())?;
    members
        .iter()
        .map(|member| match member.as_str() {
            Some(member) if member.contains(['*', '?', '[']) => Err(format!(
                "Cargo.toml lists the member {member:?}, a glob that the trial does not expand"
            )),
            Some(member) => Ok(member.to_owned()),
            None => Err("Cargo.toml lists a member that is not a string".to_owned()),
        })
        .collect()
}

/// Returns the version in the workspace manifest `root`'s
/// `[workspace.package]` table, which every crate inherits.
pub(crate) fn workspace_version(root: &str) -> Result<String, String> {
    table("Cargo.toml", root)?
        .get("workspace")
        .and_then(|workspace| workspace.get("package"))
        .and_then(|package| package.get("version"))
        .and_then(toml::Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| "Cargo.toml has no [workspace.package] version".to_owned())
}

/// Returns the crate that the member in `dir` publishes, given its
/// manifest's text, or `None` when the manifest sets `publish = false`.
pub(crate) fn published(dir: PathBuf, manifest: &str) -> Result<Option<Crate>, String> {
    let file = dir.join("Cargo.toml").display().to_string();
    let parsed = table(&file, manifest)?;
    let package = parsed
        .get("package")
        .ok_or_else(|| format!("{file} has no [package] table"))?;
    let name = package
        .get("name")
        .and_then(toml::Value::as_str)
        .ok_or_else(|| format!("{file} has no package name"))?;
    // `publish` may also be a list of registries, which still publishes.
    let publish = package
        .get("publish")
        .and_then(toml::Value::as_bool)
        .unwrap_or(true);
    Ok(publish.then(|| Crate {
        name: name.to_owned(),
        dir,
    }))
}

/// A version's major, minor and patch numbers.
type Triple = (u64, u64, u64);

/// Parses `major.minor.patch`, ignoring a pre-release or build suffix.
fn triple(version: &str) -> Option<Triple> {
    let core = version.split(['-', '+']).next()?;
    let mut parts = core.split('.').map(str::parse::<u64>);
    let triple = (
        parts.next()?.ok()?,
        parts.next()?.ok()?,
        parts.next()?.ok()?,
    );
    parts.next().is_none().then_some(triple)
}

/// Returns the newest version among the release tags that `git tag --list`
/// printed in `tags`, one per line, each `v` and a version. Lines that are
/// not such a tag, and pre-release tags, are skipped.
pub(crate) fn last_release(tags: &str) -> Option<String> {
    tags.lines()
        .filter_map(|tag| tag.trim().strip_prefix('v'))
        .filter(|version| !version.contains(['-', '+']))
        .filter_map(|version| Some((triple(version)?, version)))
        .max_by_key(|(triple, _)| *triple)
        .map(|(_, version)| version.to_owned())
}

/// Returns whether moving from `last` to `candidate` is a breaking release
/// under cargo's rules: a new major version, a new minor version while the
/// major is 0, or a new patch version while both are 0.
pub(crate) fn breaking(last: &str, candidate: &str) -> Result<bool, String> {
    let parse = |version: &str| {
        triple(version).ok_or_else(|| format!("{version:?} is not a major.minor.patch version"))
    };
    let (old, new) = (parse(last)?, parse(candidate)?);
    Ok(match old {
        (0, 0, _) => old != new,
        (0, minor, _) => new.0 != 0 || new.1 != minor,
        (major, _, _) => new.0 != major,
    })
}

/// Returns the header of the table that `line` opens, such as
/// `dependencies` for `[dependencies]`, or `None` when it opens none.
fn header(line: &str) -> Option<&str> {
    // A header line may end in a comment. A `#` inside a quoted key of a
    // header would be cut too; `unrewritten` then names what was missed.
    let line = line.split('#').next().unwrap_or_default().trim();
    let inner = line
        .strip_prefix("[[")
        .and_then(|rest| rest.strip_suffix("]]"));
    inner
        .or_else(|| {
            line.strip_prefix('[')
                .and_then(|rest| rest.strip_suffix(']'))
        })
        .map(str::trim)
}

/// Returns whether the table `header` is a dependency table, such as
/// `dependencies`, `workspace.dependencies` or
/// `target.'cfg(unix)'.dev-dependencies`.
fn is_dependency_table(header: &str) -> bool {
    DEPENDENCY_TABLES
        .iter()
        .any(|table| header == *table || header.ends_with(&format!(".{table}")))
}

/// Returns the crate that the table `header` describes on its own, as
/// `[dependencies.crumbkit]` does, when it is one of `crates`.
fn crate_table<'a>(header: &str, crates: &'a [Crate]) -> Option<&'a Crate> {
    let (table, name) = header.rsplit_once('.')?;
    if !is_dependency_table(table) {
        return None;
    }
    let name = name.trim().trim_matches('"');
    crates.iter().find(|krate| krate.name == name)
}

/// Replaces the first quoted string after `key =` in `line` with
/// `requirement`, returning `None` when the line has no such key.
fn replace_after_key(line: &str, key: &str, requirement: &str) -> Option<String> {
    let mut from = 0;
    while let Some(found) = line.get(from..)?.find(key) {
        let start = from + found;
        let end = start + key.len();
        let before = line.get(..start)?.chars().next_back();
        let boundary = before.is_none_or(|c| !(c.is_alphanumeric() || c == '-' || c == '_'));
        let rest = line.get(end..)?.trim_start();
        if boundary && let Some(value) = rest.strip_prefix('=') {
            let value = value.trim_start();
            let open = line.len() - value.len();
            if value.starts_with('"') {
                let close = open + 1 + value.get(1..)?.find('"')?;
                return Some(format!(
                    "{}\"{requirement}\"{}",
                    line.get(..open)?,
                    line.get(close + 1..)?
                ));
            }
            return None;
        }
        from = end;
    }
    None
}

/// Rewrites every requirement on one of `crates` in the manifest `text` to
/// exactly `version`, and keeps every other line as it was.
///
/// The rewrite reads lines, and so handles the forms that manifests use:
/// `name = "1.0"`, `name = { version = "1.0", ... }` on one line, and a
/// `[dependencies.name]` table with a `version = "1.0"` line. It misses a
/// quoted key, an inline table split over several lines and a dependency
/// renamed with `package =`. [`unrewritten`] parses the result as TOML and names every
/// requirement that the rewrite missed, so a missed form stops the trial; a
/// TOML editor such as `toml_edit` replaces the line reading if a trial app
/// needs one of those forms.
pub(crate) fn rewrite(text: &str, crates: &[Crate], version: &str) -> String {
    let requirement = format!("={version}");
    let mut section = String::new();
    let mut lines = Vec::new();
    for line in text.split_inclusive('\n') {
        if let Some(header) = header(line) {
            header.clone_into(&mut section);
            lines.push(line.to_owned());
            continue;
        }
        let rewritten = if crate_table(&section, crates).is_some() {
            replace_after_key(line, "version", &requirement)
        } else if is_dependency_table(&section) {
            line.split_once('=').and_then(|(key, value)| {
                let key = key.trim().trim_matches('"');
                if !crates.iter().any(|krate| krate.name == key) {
                    return None;
                }
                if value.trim_start().starts_with('"') {
                    replace_after_key(line, key, &requirement)
                } else {
                    replace_after_key(line, "version", &requirement)
                }
            })
        } else {
            None
        };
        lines.push(rewritten.unwrap_or_else(|| line.to_owned()));
    }
    lines.concat()
}

/// Returns the dependency tables directly under `parent`, each named with
/// `prefix` before its own name.
fn dependency_tables<'a>(prefix: &str, parent: &'a toml::Table) -> Vec<(String, &'a toml::Table)> {
    DEPENDENCY_TABLES
        .iter()
        .filter_map(|name| {
            let table = parent.get(*name).and_then(toml::Value::as_table)?;
            Some((format!("{prefix}{name}"), table))
        })
        .collect()
}

/// Returns each dependency on one of `crates` in the manifest `text` whose
/// requirement is not exactly `version`, as `table name: requirement`,
/// renamed dependencies included. A dependency that inherits its requirement with `workspace = true` is
/// checked where the workspace manifest gives it.
pub(crate) fn unrewritten(
    file: &str,
    text: &str,
    crates: &[Crate],
    version: &str,
) -> Result<Vec<String>, String> {
    let manifest = table(file, text)?;
    let requirement = format!("={version}");
    let mut tables = dependency_tables("", &manifest);
    if let Some(workspace) = manifest.get("workspace").and_then(toml::Value::as_table) {
        tables.extend(dependency_tables("workspace.", workspace));
    }
    if let Some(targets) = manifest.get("target").and_then(toml::Value::as_table) {
        for (target, value) in targets {
            if let Some(target_table) = value.as_table() {
                tables.extend(dependency_tables(
                    &format!("target.{target}."),
                    target_table,
                ));
            }
        }
    }

    let mut missed = Vec::new();
    for (name, table) in tables {
        for (key, value) in table {
            // A dependency renamed with `package =` names its crate there.
            let package = value
                .get("package")
                .and_then(toml::Value::as_str)
                .unwrap_or(key);
            let Some(krate) = crates.iter().find(|krate| krate.name == package) else {
                continue;
            };
            let found = match value {
                toml::Value::String(found) => Some(found.as_str()),
                toml::Value::Table(dependency) => {
                    if dependency.get("workspace").and_then(toml::Value::as_bool) == Some(true) {
                        continue;
                    }
                    dependency.get("version").and_then(toml::Value::as_str)
                }
                _ => None,
            };
            if found != Some(requirement.as_str()) {
                let found = found.unwrap_or("no version");
                missed.push(format!("{file} [{name}] {}: {found}", krate.name));
            }
        }
    }
    Ok(missed)
}

/// Escapes `text` as a TOML basic string, quotes included.
fn toml_string(text: &str) -> String {
    let mut quoted = String::with_capacity(text.len() + 2);
    quoted.push('"');
    for c in text.chars() {
        match c {
            '"' => quoted.push_str("\\\""),
            '\\' => quoted.push_str("\\\\"),
            c => quoted.push(c),
        }
    }
    quoted.push('"');
    quoted
}

/// Appends a `[patch.crates-io]` table to the workspace manifest `root`
/// that points every one of `crates` at its folder in this checkout.
///
/// Every published crate is patched, the ones the app does not name
/// included, because the crates the app names depend on the others and a
/// mix of patched and published crumbkit crates does not build. A
/// manifest that already has a `[patch.crates-io]` table is refused,
/// because the trial does not merge two such tables.
pub(crate) fn add_patch(root: &str, crates: &[Crate]) -> Result<String, String> {
    if root
        .lines()
        .any(|line| header(line) == Some("patch.crates-io"))
    {
        return Err(format!(
            "{APP}'s Cargo.toml already has a [patch.crates-io] table, which the trial does not merge"
        ));
    }
    let mut patched = root.to_owned();
    if !patched.ends_with('\n') {
        patched.push('\n');
    }
    patched.push_str("\n[patch.crates-io]\n");
    for krate in crates {
        let path = toml_string(&krate.dir.display().to_string());
        patched.push_str(&format!("{} = {{ path = {path} }}\n", krate.name));
    }
    Ok(patched)
}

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
    if old.len().saturating_mul(new.len()) > DIFF_CELLS {
        for line in &old {
            out.push_str(&format!("-{line}\n"));
        }
        for line in &new {
            out.push_str(&format!("+{line}\n"));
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
            out.push_str(&format!(" {}\n", old[i]));
            i += 1;
            j += 1;
        } else if i < old.len()
            && (j == new.len() || common[(i + 1) * width + j] >= common[i * width + j + 1])
        {
            // On a tie the removed line comes first, as in a unified diff.
            out.push_str(&format!("-{}\n", old[i]));
            i += 1;
        } else {
            out.push_str(&format!("+{}\n", new[j]));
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
