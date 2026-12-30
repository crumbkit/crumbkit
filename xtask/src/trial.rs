//! The release trial's decisions (ADR-0317): the published crates of the
//! workspace, the rewrite of a trial app's crumbkit requirements, the
//! `[patch.crates-io]` table that points them at this checkout, and the
//! summary that compares the app's default screens under the published
//! crumbkit and under the candidate.
//!
//! [`run`] clones the trial app, builds it twice and runs its commands, and
//! [`summary`] compares the screens; every function here is pure.

use std::fmt::Write as _;
use std::path::PathBuf;

pub(crate) use summary::{Screen, Side, Trial};

pub(crate) mod run;
pub(crate) mod summary;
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
        // Writing to a String cannot fail.
        let _ = writeln!(patched, "{} = {{ path = {path} }}", krate.name);
    }
    Ok(patched)
}
