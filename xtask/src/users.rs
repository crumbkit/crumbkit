//! The users check's decisions: the parse of users.toml, the register of
//! the features that crumbkit added for two repositories (ADR-0287), and
//! the judgement of each feature from what a search of its users found.
//!
//! A feature waits for 60 days after it was added. After that it passes
//! when two of its named repositories use it, or when its entry gives a
//! reason, and is short otherwise. [`run`] clones and searches the
//! repositories and prints the report; every function here is pure.

use std::collections::HashSet;
use std::fmt;

use jiff::civil::Date;
use serde::Deserialize;

pub(crate) mod run;
#[cfg(test)]
mod tests;

/// The register, from the repository's root.
pub(crate) const REGISTER: &str = "users.toml";

/// The days after its `added` date that a feature waits before it is judged.
const WAIT_DAYS: i32 = 60;

/// The number of using repositories that a judged feature needs.
const NEEDED: usize = 2;

/// The repository that a feature's users never include.
const CRUMBKIT: &str = "crumbkit/crumbkit";

/// The register as TOML gives it. An unknown key is refused, so a mistyped
/// key such as `reasons` cannot drop a reason without notice.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Register {
    #[serde(default)]
    feature: Vec<Entry>,
}

/// One `[[feature]]` entry as TOML gives it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    item: String,
    search: String,
    added: String,
    users: Vec<String>,
    reason: Option<String>,
}

/// A feature that the register records.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Feature {
    /// The feature's name, such as `Leaf::notes`.
    pub(crate) item: String,
    /// The text whose presence in a `.rs` file shows a use, such as `.notes(`.
    pub(crate) search: String,
    /// The day the pull request that added the feature merged.
    pub(crate) added: Date,
    /// The public repositories, as `owner/name`, that need the feature.
    pub(crate) users: Vec<String>,
    /// Why the feature stays with fewer than two users found, if it may.
    pub(crate) reason: Option<String>,
}

/// What the search of one named repository found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Lookup {
    /// A `.rs` file of the repository holds the search text.
    Uses,
    /// The repository was cloned, and no `.rs` file holds the search text.
    NoMatch,
    /// The repository could not be cloned, so its use is unknown.
    NotCloned,
}

/// A feature's state on the day it is judged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum State {
    /// The feature is 60 days old or younger.
    Waiting,
    /// Two or more of the named repositories use the feature.
    Met,
    /// Fewer than two use it, and the entry gives a reason.
    Excused,
    /// Fewer than two use it, and the entry gives no reason.
    Short,
}

/// One feature's judgement, which the report prints as one line and a line
/// for each named repository that does not count.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Judged {
    item: String,
    search: String,
    age: i32,
    named: usize,
    missing: Vec<(String, Lookup)>,
    pub(crate) state: State,
}

/// The report of every judged feature. It passes when no feature is short.
#[derive(Debug)]
pub(crate) struct Report(pub(crate) Vec<Judged>);

impl Report {
    /// Returns whether every feature is waiting, met or excused.
    pub(crate) fn passes(&self) -> bool {
        self.0.iter().all(|judged| judged.state != State::Short)
    }
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.0.is_empty() {
            return writeln!(f, "users: no features are recorded");
        }
        for judged in &self.0 {
            let found = judged.named - judged.missing.len();
            let state = match judged.state {
                State::Waiting => "waiting",
                State::Met => "met",
                State::Excused => "excused",
                State::Short => "short",
            };
            let (item, age, named) = (&judged.item, judged.age, judged.named);
            writeln!(
                f,
                "{item}: {age} days, {found} of {named} users found, {state}"
            )?;
            for (repository, lookup) in &judged.missing {
                match lookup {
                    Lookup::NotCloned => writeln!(f, "  {repository}: could not be cloned")?,
                    _ => writeln!(f, "  {repository}: no .rs file holds {:?}", judged.search)?,
                }
            }
        }
        Ok(())
    }
}

/// Parses users.toml. It refuses an unknown key, a blank item, search or
/// reason, an `added` date that is not a real `YYYY-MM-DD` day, a user that
/// is not `owner/name`, a user named twice, and crumbkit/crumbkit as a user.
pub(crate) fn parse(text: &str) -> Result<Vec<Feature>, String> {
    let register: Register =
        toml::from_str(text).map_err(|error| format!("{REGISTER}: {error}"))?;
    register.feature.into_iter().map(feature).collect()
}

/// Checks one entry and returns its feature.
fn feature(entry: Entry) -> Result<Feature, String> {
    let item = entry.item;
    let refuse = |why: String| Err(format!("{REGISTER}: the feature {item:?} {why}"));
    if item.trim().is_empty() || entry.search.trim().is_empty() {
        return refuse("has a blank item or search".to_owned());
    }
    if entry
        .reason
        .as_deref()
        .is_some_and(|reason| reason.trim().is_empty())
    {
        return refuse("has a blank reason; give one in words or leave it out".to_owned());
    }
    let Ok(added) = entry.added.parse::<Date>() else {
        return refuse(format!(
            "has the added date {:?}, which is not a real YYYY-MM-DD day",
            entry.added
        ));
    };
    let mut seen = HashSet::new();
    for user in &entry.users {
        if !is_repository(user) {
            return refuse(format!("names the user {user:?}, which is not owner/name"));
        }
        if user == CRUMBKIT {
            return refuse(format!("names {CRUMBKIT}, which is never one of its users"));
        }
        if !seen.insert(user) {
            return refuse(format!("names the user {user} twice"));
        }
    }
    Ok(Feature {
        item,
        search: entry.search,
        added,
        users: entry.users,
        reason: entry.reason,
    })
}

/// Returns whether `name` is a GitHub `owner/name`: two parts of ASCII
/// letters, digits, `-`, `_` and `.`, where neither starts with `-` or `.`.
/// The check keeps a user from reaching git as an option or another path.
fn is_repository(name: &str) -> bool {
    let part = |part: &str| {
        !part.is_empty()
            && !part.starts_with(['-', '.'])
            && part
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"-_.".contains(&byte))
    };
    matches!(name.split_once('/'), Some((owner, repo)) if part(owner) && part(repo))
}

/// Judges `feature` on `today`, given what the search of each named user
/// found in `lookups`.
pub(crate) fn judge(feature: &Feature, today: Date, lookups: Vec<(String, Lookup)>) -> Judged {
    let age = (today - feature.added).get_days();
    let named = lookups.len();
    let missing: Vec<_> = lookups
        .into_iter()
        .filter(|(_, lookup)| *lookup != Lookup::Uses)
        .collect();
    let state = if age <= WAIT_DAYS {
        State::Waiting
    } else if named - missing.len() >= NEEDED {
        State::Met
    } else if feature.reason.is_some() {
        State::Excused
    } else {
        State::Short
    };
    Judged {
        item: feature.item.clone(),
        search: feature.search.clone(),
        age,
        named,
        missing,
        state,
    }
}
