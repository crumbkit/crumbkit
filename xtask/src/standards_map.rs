//! The standards-map command's decisions: whether crumbkit's adoption map,
//! crumbkit-standards.toml, and its index, standards/crumbkit.toml, move to
//! the release that the workspace version names, and the rewrite of the map.
//!
//! The map moves once the tag of the workspace version exists, which is as
//! soon as the release publishes. It stops, so that a person writes the pull
//! request instead, when the profiles or the baseline changed between the
//! two releases, because each changed rule needs a person to take or except
//! it (docs/standards/adoption.md), or when trew's write-index does not
//! reproduce the committed index. [`run`] runs git and write-index and
//! writes the files; every function here is pure.

use std::fmt;

pub(crate) mod run;
#[cfg(test)]
mod tests;

/// The adoption map, from the repository's root.
pub(crate) const MAP: &str = "crumbkit-standards.toml";

/// The map's index, which trew's write-index writes, from the repository's
/// root.
pub(crate) const INDEX: &str = "standards/crumbkit.toml";

/// The folders whose changes between two releases a person must take or
/// except before the map moves.
pub(crate) const RULE_PATHS: [&str; 2] = ["profiles", "baseline"];

/// The standard's name, which write-index takes as the name of its clone.
pub(crate) const STANDARD: &str = "crumbkit";

/// The repository that the index names as the standard's source.
pub(crate) const SOURCE: &str = "crumbkit/crumbkit";

/// A release version of three numbers, such as 0.6.10.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Version {
    pub(crate) major: u64,
    pub(crate) minor: u64,
    pub(crate) patch: u64,
}

impl Version {
    /// Returns the version `0.6.10`, or `None` when `text` is not three
    /// numbers joined by dots.
    fn parse(text: &str) -> Option<Self> {
        let mut parts = text.split('.').map(|part| part.parse::<u64>().ok());
        let version = Self {
            major: parts.next()??,
            minor: parts.next()??,
            patch: parts.next()??,
        };
        parts.next().is_none().then_some(version)
    }

    /// The name of this version's release tag, such as `v0.6.10`.
    pub(crate) fn tag(self) -> String {
        format!("v{self}")
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// A release that the map adopts: its version and its tag commit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Adopted {
    pub(crate) version: Version,
    pub(crate) commit: String,
}

/// What the command does with the map.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Step {
    /// The map already names the workspace version.
    Current(Version),
    /// The tag of the workspace version does not exist yet, because its
    /// release has not published.
    Untagged(Version),
    /// The map moves from one release to the next.
    Move { from: Adopted, to: Adopted },
}

/// What one run of the command did.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// The map already names the workspace version, and nothing changed.
    Current(Version),
    /// The workspace version has no tag yet, and nothing changed.
    Untagged(Version),
    /// The command rewrote the map and the index to name this version.
    Moved(Version),
    /// The command changed nothing, and a person must write the pull request.
    Stopped(Stop),
}

/// A reason the map cannot move by itself.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Stop {
    /// The map names a release later than the workspace version.
    MapAhead {
        adopted: Version,
        workspace: Version,
    },
    /// The profiles or the baseline changed between the two releases.
    RulesChanged {
        from: Adopted,
        to: Adopted,
        paths: Vec<String>,
    },
    /// write-index at the map's commit does not print the committed index.
    IndexNotReproduced { from: Adopted },
    /// The new index differs from the committed one in a line other than
    /// its `commit` line.
    IndexChanged { to: Adopted, lines: Vec<String> },
}

impl fmt::Display for Stop {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MapAhead { adopted, workspace } => write!(
                f,
                "{MAP} names {adopted}, which is later than the workspace version {workspace}; \
                 a person must correct the map by hand"
            ),
            Self::RulesChanged { from, to, paths } => write!(
                f,
                "the profiles or the baseline changed between {} and {}, in {}; a person must \
                 write the pull request that moves {MAP} to {} and takes or excepts those \
                 rules (docs/standards/adoption.md)",
                from.version.tag(),
                to.version.tag(),
                paths.join(", "),
                to.version,
            ),
            Self::IndexNotReproduced { from } => write!(
                f,
                "trew's write-index at {} ({}) does not reproduce the committed {INDEX}; a \
                 person must refresh the index first, then write the pull request that moves \
                 the map",
                from.version.tag(),
                from.commit,
            ),
            Self::IndexChanged { to, lines } => write!(
                f,
                "write-index at {} changes lines of {INDEX} other than its commit: {}; a \
                 person must write the pull request that moves {MAP} to {}",
                to.version.tag(),
                lines.join("; "),
                to.version,
            ),
        }
    }
}

/// Returns the value of the single-line `key = "value"` in `line`, or
/// `None` when the line does not start with `key`.
fn quoted_value<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let rest = line.strip_prefix(key)?.trim_start().strip_prefix('=')?;
    rest.trim().strip_prefix('"')?.strip_suffix('"')
}

/// Returns `text` when it is a commit named as 40 lowercase hex digits.
fn commit(text: &str) -> Option<String> {
    (text.len() == 40
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
    .then(|| text.to_owned())
}

/// Returns the release that the map's `standards` line names.
///
/// This reads the one line that starts with `standards = {` and the
/// `version` and `commit` keys inside it, in the form that the map has
/// always written them, and does not parse TOML (RUST-10). It refuses a
/// table spread over several lines or written as `[standards]`, and a key
/// in single quotes. A TOML parser, such as the `toml` crate that
/// cargo-crumbkit's tests use, replaces it once the map writes the table in
/// another form.
pub(crate) fn adopted(map: &str) -> Result<Adopted, String> {
    let line = standards_line(map)?;
    let inner = line
        .trim_end()
        .strip_suffix('}')
        .and_then(|line| line.split_once('{'))
        .map(|(_, inner)| inner)
        .ok_or_else(|| format!("{MAP}'s standards line is not an inline table: {line}"))?;
    let mut version = None;
    let mut named = None;
    for pair in inner.split(',') {
        let pair = pair.trim();
        version = version.or_else(|| quoted_value(pair, "version").and_then(Version::parse));
        named = named.or_else(|| quoted_value(pair, "commit").and_then(commit));
    }
    match (version, named) {
        (Some(version), Some(commit)) => Ok(Adopted { version, commit }),
        _ => Err(format!(
            "{MAP}'s standards line does not name a version of three numbers and a commit of \
             40 lowercase hex digits: {line}"
        )),
    }
}

/// Returns the map's one line that starts with `standards = {`.
fn standards_line(map: &str) -> Result<&str, String> {
    let mut lines = map.lines().filter(|line| is_standards_line(line));
    match (lines.next(), lines.next()) {
        (Some(line), None) => Ok(line),
        _ => Err(format!(
            "{MAP} must have exactly one line that starts with `standards = {{`"
        )),
    }
}

/// Returns whether `line` is the map's `standards` line.
fn is_standards_line(line: &str) -> bool {
    line.strip_prefix("standards")
        .and_then(|rest| rest.trim_start().strip_prefix('='))
        .is_some_and(|rest| rest.trim_start().starts_with('{'))
}

/// Returns the version of the root Cargo.toml's `[workspace.package]`.
///
/// This reads the lines of that table up to the next header and does not
/// parse TOML (RUST-10). It handles `version = "X.Y.Z"` on one line, which
/// is how release-plz writes it, and misses a version given in a dotted key
/// or an inline table. A TOML parser replaces it if release-plz ever writes
/// the version in another form.
pub(crate) fn workspace_version(cargo_toml: &str) -> Result<Version, String> {
    cargo_toml
        .lines()
        .skip_while(|line| line.trim() != "[workspace.package]")
        .skip(1)
        .take_while(|line| !line.trim_start().starts_with('['))
        .find_map(|line| quoted_value(line.trim(), "version"))
        .and_then(Version::parse)
        .ok_or_else(|| {
            "Cargo.toml's [workspace.package] gives no version of three numbers".to_owned()
        })
}

/// Returns the `groups_commit` of the committed index, the crumbkit/standards
/// commit that write-index takes the group titles from. The index is
/// write-index's output, which writes the key on one line of its own.
pub(crate) fn groups_commit(index: &str) -> Result<String, String> {
    index
        .lines()
        .find_map(|line| quoted_value(line, "groups_commit"))
        .and_then(commit)
        .ok_or_else(|| format!("{INDEX} names no groups_commit of 40 lowercase hex digits"))
}

/// Decides what to do with a map that adopts `adopted`, in a workspace at
/// `workspace`, where `tag` is the commit of the workspace version's tag
/// when it exists.
pub(crate) fn decide(
    adopted: &Adopted,
    workspace: Version,
    tag: Option<&str>,
) -> Result<Step, Stop> {
    if adopted.version > workspace {
        return Err(Stop::MapAhead {
            adopted: adopted.version,
            workspace,
        });
    }
    if adopted.version == workspace {
        return Ok(Step::Current(workspace));
    }
    Ok(match tag {
        None => Step::Untagged(workspace),
        Some(tag) => Step::Move {
            from: adopted.clone(),
            to: Adopted {
                version: workspace,
                commit: tag.to_owned(),
            },
        },
    })
}

/// Stops when `paths`, the files under [`RULE_PATHS`] that differ between
/// the two releases, names a file.
pub(crate) fn rules_unchanged(
    from: &Adopted,
    to: &Adopted,
    paths: Vec<String>,
) -> Result<(), Stop> {
    if paths.is_empty() {
        Ok(())
    } else {
        Err(Stop::RulesChanged {
            from: from.clone(),
            to: to.clone(),
            paths,
        })
    }
}

/// Returns each line in which the index `new` differs from `old`, other than
/// the `commit = ` line, as `- <old line>` and `+ <new line>`.
pub(crate) fn index_differences(old: &str, new: &str) -> Vec<String> {
    let old: Vec<&str> = old.lines().collect();
    let new: Vec<&str> = new.lines().collect();
    let mut differences = Vec::new();
    for at in 0..old.len().max(new.len()) {
        let (before, after) = (old.get(at), new.get(at));
        if before == after {
            continue;
        }
        let commits = before.zip(after).is_some_and(|(before, after)| {
            quoted_value(before, "commit").is_some() && quoted_value(after, "commit").is_some()
        });
        if commits {
            continue;
        }
        differences.extend(before.map(|line| format!("- {line}")));
        differences.extend(after.map(|line| format!("+ {line}")));
    }
    differences
}

/// Returns `map` with its `standards` line naming `to`, and every other line
/// as it was.
pub(crate) fn rewrite_map(map: &str, to: &Adopted) -> Result<String, String> {
    standards_line(map)?;
    let line = format!(
        "standards = {{ version = \"{}\", commit = \"{}\" }}",
        to.version, to.commit
    );
    Ok(map
        .split_inclusive('\n')
        .map(|text| {
            if is_standards_line(text) {
                let ending = &text[text.trim_end_matches(['\r', '\n']).len()..];
                format!("{line}{ending}")
            } else {
                text.to_owned()
            }
        })
        .collect())
}
