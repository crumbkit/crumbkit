//! The checks that crumbkit's standards.toml adopts crumbkit's own standard
//! for cargo-crumbkit, the one program that crumbkit publishes: the adoption
//! map binds each rule of the profiles of the crumbkit crates that
//! cargo-crumbkit uses, follows cargo-crumbkit's dependencies and the
//! workspace version, points every binding and exception at files that
//! exist, and CI runs trew's compliance workflow on it with the gate on and
//! the `docs-tree` job's results for REPO-6, REPO-8 and REPO-9.
//! On main, CI also uploads trew's report with the results of the suite
//! `gates`, whose cases are the jobs that test crumbkit, the `file-size`
//! job's result for REPO-12 and the `docs-tree` job's results for REPO-6,
//! REPO-8 and REPO-9.
//!
//! The library crates and the examples of the workspace are what the
//! profiles describe, so the map leaves them out and records that choice as
//! an exception to KIT-7.

#![cfg(test)]
#![cfg_attr(test, allow(clippy::disallowed_methods, reason = "BASE-5: test code"))]

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Map, Value};
use toml::de::{DeTable, DeValue};

/// The program whose dependencies choose the profiles.
const PROGRAM: &str = "cargo-crumbkit";

/// The first crumbkit release whose tag holds profiles, and so the oldest
/// version the map can name.
const FIRST_PROFILES_RELEASE: (u64, u64, u64) = (0, 6, 5);

/// Each profile of crumbkit's standard with the prefix of its rule ids. The
/// `crumbkit` profile's ids are `KIT-<number>`, so it comes last.
const PROFILES: [(&str, &str); 5] = [
    ("crumbkit-durable", "KIT-DUR-"),
    ("crumbkit-process", "KIT-PROC-"),
    ("crumbkit-skills", "KIT-SKILL-"),
    ("crumbkit-usage", "KIT-USE-"),
    ("crumbkit", "KIT-"),
];

/// The commit of trew's tag v0.9.0, whose compliance workflow the
/// `standards` and `compliance` jobs of ci.yml call. v0.4.0 is the first
/// release that judges a word limit and takes `gate`, and v0.9.0 is the
/// release whose report lists each adopted standard's commit.
const TREW_V0_9_0: &str = "16e6aa0a8a2824a3da36bc54a9dad624fff3eac2";

/// The jobs of ci.yml that are the cases of standards.toml's suite `gates`,
/// in the order of their `[[job]]` entries in standards.toml.
const GATES_CASES: [&str; 5] = ["lane", "crumbkit", "features", "profiles", "macos"];

/// The rules of crumbkit's standard that the `lane` job checks, in the
/// order of the `judges` of its `[[job]]` in standards.toml. The shared
/// lane runs clippy and the tests on the whole workspace with every
/// feature, which run every check that crumbkit-standards.toml binds to
/// these rules.
const LANE_RULES: [&str; 12] = [
    "KIT-1",
    "KIT-2",
    "KIT-3",
    "KIT-4",
    "KIT-5",
    "KIT-6",
    "KIT-7",
    "KIT-9",
    "KIT-DUR-1",
    "KIT-DUR-2",
    "KIT-PROC-1",
    "KIT-SKILL-1",
];

/// The rules that crumbkit-standards.toml binds and excepts because
/// cargo-crumbkit does not meet them yet, in the order of `UNMET_RESULTS`.
/// No job checks them, so that file fails each of them.
const UNMET_RULES: [&str; 3] = ["KIT-8", "KIT-USE-1", "KIT-USE-2"];

/// The committed results file that fails `UNMET_RULES`.
const UNMET_RESULTS: &str = "standards/unmet-results.json";

/// The job of ci.yml that uploads `UNMET_RESULTS` and the `docs-tree`
/// job's results file together as the artifact `REPORT_RESULTS`, which the
/// `compliance` job reports with.
const UNMET_JOB: &str = "unmet";

/// The artifact of the `unmet` job. trew's compliance workflow reads one
/// artifact, so it holds every results file that `compliance` passes.
const REPORT_RESULTS: &str = "report-results";

/// The job of ci.yml that runs crumbkit/standards' docs-tree.yml, which
/// judges REPO-6, REPO-8 and REPO-9 and uploads its results file as the
/// artifact of the same name.
const DOCS_TREE_JOB: &str = "docs-tree";

/// The job of ci.yml that checks REPO-12 on pull requests and in each run
/// on main, and whose `[[job]]` in standards.toml gives REPO-12 its result.
/// It is not a case of the suite `gates`, and its entry comes last.
const FILE_SIZE_JOB: &str = "file-size";

/// The conditions of the jobs that run only on main, outside pull requests
/// and the merge queue, whatever the results of the jobs they need.
const MAIN_ONLY: [&str; 4] = [
    "!cancelled()",
    "github.event_name != 'pull_request'",
    "github.event_name != 'merge_group'",
    "github.ref == 'refs/heads/main'",
];

/// The repository's root, two levels above this package.
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Returns the text of the file `name` under the repository root.
fn text(name: &str) -> String {
    std::fs::read_to_string(root().join(name))
        .unwrap_or_else(|error| panic!("{name} is in the repository: {error}"))
}

/// Returns the TOML file `name` under the repository root as JSON, so the
/// tests look values up with `serde_json`. A datetime becomes its text, and
/// an integer or a float becomes its text too, so a test compares a number
/// as text.
fn document(name: &str) -> Value {
    let text = text(name);
    let table = DeTable::parse(&text)
        .unwrap_or_else(|error| panic!("{name} is valid TOML: {error}"))
        .into_inner();
    json_table(&table)
}

/// Returns `table` as a JSON object.
fn json_table(table: &DeTable<'_>) -> Value {
    Value::Object(
        table
            .iter()
            .map(|(key, value)| (key.get_ref().to_string(), json(value.get_ref())))
            .collect::<Map<String, Value>>(),
    )
}

/// Returns `value` as JSON.
fn json(value: &DeValue<'_>) -> Value {
    match value {
        DeValue::String(text) => Value::String(text.to_string()),
        DeValue::Integer(number) => Value::String(number.as_str().to_owned()),
        DeValue::Float(number) => Value::String(number.as_str().to_owned()),
        DeValue::Boolean(flag) => Value::Bool(*flag),
        DeValue::Datetime(datetime) => Value::String(datetime.to_string()),
        DeValue::Array(values) => {
            Value::Array(values.iter().map(|item| json(item.get_ref())).collect())
        }
        DeValue::Table(table) => json_table(table),
    }
}

/// Returns the string that `value` holds under `key`.
fn string<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key]
        .as_str()
        .unwrap_or_else(|| panic!("{value} gives no string `{key}`"))
}

/// Returns the strings of the array that `value` holds under `key`.
fn strings(value: &Value, key: &str) -> Vec<String> {
    value[key]
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

/// Returns the tables of the array of tables `key` in `value`.
fn tables<'a>(value: &'a Value, key: &str) -> Vec<&'a Value> {
    value[key]
        .as_array()
        .map(|items| items.iter().collect())
        .unwrap_or_default()
}

/// Returns the profile whose rules `rule` belongs to.
fn profile_of(rule: &str) -> &'static str {
    PROFILES
        .iter()
        .find(|(_, prefix)| {
            rule.strip_prefix(prefix)
                .is_some_and(|rest| !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()))
        })
        .map_or_else(
            || panic!("{rule} belongs to no profile of crumbkit's standard"),
            |(profile, _)| *profile,
        )
}

/// Returns the ids of the rules that the index standards/crumbkit.toml
/// lists for the profiles that crumbkit-standards.toml adopts.
fn adopted_rules() -> BTreeSet<String> {
    let profiles = strings(&document("crumbkit-standards.toml"), "profiles");
    let index = document("standards/crumbkit.toml");
    index["rules"]
        .as_object()
        .expect("the index lists its rules under [rules]")
        .keys()
        .filter(|rule| profiles.iter().any(|profile| profile == profile_of(rule)))
        .cloned()
        .collect()
}

/// Returns the version `0.6.5` as `(0, 6, 5)`.
fn version(text: &str) -> (u64, u64, u64) {
    parsed_version(text).unwrap_or_else(|| panic!("{text} is a version of three numbers"))
}

/// Returns the version `0.6.5` as `(0, 6, 5)`, or `None` when `text` is not
/// three numbers joined by dots, such as `Unreleased`.
fn parsed_version(text: &str) -> Option<(u64, u64, u64)> {
    let parts: Vec<u64> = text
        .split('.')
        .map(str::parse)
        .collect::<Result<_, _>>()
        .ok()?;
    match parts[..] {
        [major, minor, patch] => Some((major, minor, patch)),
        _ => None,
    }
}

/// Returns the version of each release heading of the changelog `text`,
/// such as `## [0.6.3](https://...) - 2026-12-02`, in the file's order. The
/// `## [Unreleased]` heading names no version, so it is left out.
fn release_headings(text: &str) -> Vec<(u64, u64, u64)> {
    text.lines()
        .filter_map(|line| line.strip_prefix("## ["))
        .filter_map(|rest| rest.split_once(']'))
        .filter_map(|(name, _)| parsed_version(name))
        .collect()
}

/// Checks that the map's version `adopted` is the workspace version
/// `workspace`, or no older than the newest release heading of `changelog`
/// before the workspace version, so the map trails the workspace by at most
/// one release, and returns the problem when it does not.
// The changelog has no heading for a release without entries, such as 0.6.4
// and 0.6.5, so the check admits every version from the newest heading
// before the workspace version up to it, which can span such releases.
// Comparing with the release tags would name each release, but CI's
// checkout holds no tags.
fn trails_by_at_most_one_release(
    adopted: (u64, u64, u64),
    workspace: (u64, u64, u64),
    changelog: &str,
) -> Result<(), String> {
    if adopted == workspace {
        return Ok(());
    }
    let previous = release_headings(changelog)
        .into_iter()
        .filter(|release| *release < workspace)
        .max()
        .ok_or_else(|| {
            format!(
                "the map names {adopted:?} and CHANGELOG.md has no release heading before the workspace version {workspace:?}"
            )
        })?;
    if previous <= adopted && adopted < workspace {
        Ok(())
    } else {
        Err(format!(
            "the map names {adopted:?}, and it must be the workspace version {workspace:?} or no older than {previous:?}, the newest release heading of CHANGELOG.md before it"
        ))
    }
}

#[test]
fn standards_toml_adopts_crumbkits_standard_with_its_index() {
    let standards = document("standards.toml");
    assert_eq!(string(&standards, "schema"), "trew/standards/v3");
    assert_eq!(string(&standards, "repository"), "crumbkit/crumbkit");
    assert_eq!(string(&standards, "set"), "crumbkit/standards");
    let adopted: Vec<(&str, &str)> = tables(&standards, "adopt")
        .into_iter()
        .map(|adopt| (string(adopt, "file"), string(adopt, "index")))
        .collect();
    assert_eq!(
        adopted,
        [
            ("crumbkit-standards.toml", "standards/crumbkit.toml"),
            ("repo-standards.toml", "standards/repo-standards.toml")
        ]
    );
    let index = document("standards/crumbkit.toml");
    assert_eq!(string(&index, "schema"), "trew/index/v5");
    assert_eq!(string(&index, "standard"), "crumbkit");
    assert_eq!(string(&index, "source"), "crumbkit/crumbkit");
    let map = document("crumbkit-standards.toml");
    assert_eq!(string(&map, "schema"), "crumbkit/adoption/v1");
    assert_eq!(
        string(&map["standards"], "commit"),
        string(&index, "commit"),
        "the map and the index name the same crumbkit commit"
    );
}

#[test]
fn the_map_names_a_release_with_profiles_that_is_not_later_than_the_workspace_version() {
    let map = document("crumbkit-standards.toml");
    let adopted = version(string(&map["standards"], "version"));
    let workspace = version(env!("CARGO_PKG_VERSION"));
    assert!(
        adopted >= FIRST_PROFILES_RELEASE,
        "crumbkit-standards.toml names {adopted:?}, and the first release with profiles is {FIRST_PROFILES_RELEASE:?}"
    );
    assert!(
        adopted <= workspace,
        "crumbkit-standards.toml names {adopted:?}, which is later than the workspace version {workspace:?}"
    );
}

/// A changelog whose release headings skip 0.6.4 and 0.6.5, as crumbkit's
/// does, with the heading of 0.6.6 joined to the line after it, as the
/// heading of 0.4.1 in crumbkit's changelog is.
const CHANGELOG_FIXTURE: &str = "\
# Changelog

## [Unreleased]
## [0.6.6](https://github.com/crumbkit/crumbkit/compare/v0.6.5...v0.6.6) - 2026-12-06### Added

- an entry

## [0.6.3](https://github.com/crumbkit/crumbkit/compare/v0.6.2...v0.6.3) - 2026-12-02
## [0.6.2](https://github.com/crumbkit/crumbkit/compare/v0.6.1...v0.6.2) - 2026-11-19
";

#[test]
fn the_map_names_the_workspace_version_or_a_release_no_older_than_the_one_before_it() {
    let map = document("crumbkit-standards.toml");
    let adopted = version(string(&map["standards"], "version"));
    let workspace = version(env!("CARGO_PKG_VERSION"));
    if let Err(problem) = trails_by_at_most_one_release(adopted, workspace, &text("CHANGELOG.md")) {
        panic!("crumbkit-standards.toml: {problem}");
    }
}

#[test]
fn a_map_version_two_releases_behind_the_workspace_is_refused() {
    let problem = trails_by_at_most_one_release((0, 6, 2), (0, 6, 6), CHANGELOG_FIXTURE)
        .expect_err("0.6.2 is two releases behind 0.6.6");
    assert!(problem.contains("(0, 6, 3)"), "{problem}");
}

#[test]
fn the_workspace_version_and_the_release_before_it_are_admitted() {
    for adopted in [(0, 6, 6), (0, 6, 3)] {
        assert_eq!(
            trails_by_at_most_one_release(adopted, (0, 6, 6), CHANGELOG_FIXTURE),
            Ok(()),
            "{adopted:?}"
        );
    }
}

#[test]
fn a_release_without_a_heading_between_the_two_is_admitted() {
    assert_eq!(
        trails_by_at_most_one_release((0, 6, 5), (0, 6, 6), CHANGELOG_FIXTURE),
        Ok(())
    );
}

#[test]
fn a_map_version_with_no_release_heading_before_the_workspace_is_refused() {
    let problem = trails_by_at_most_one_release((0, 6, 1), (0, 6, 2), CHANGELOG_FIXTURE)
        .expect_err("the fixture has no heading before 0.6.2");
    assert!(problem.contains("no release heading"), "{problem}");
}

#[test]
fn crumbkit_standards_toml_binds_each_rule_of_each_adopted_profile_once() {
    let map = document("crumbkit-standards.toml");
    let bound: Vec<String> = tables(&map, "binding")
        .into_iter()
        .map(|binding| string(binding, "rule").to_owned())
        .collect();
    let unique: BTreeSet<String> = bound.iter().cloned().collect();
    assert_eq!(
        bound.len(),
        unique.len(),
        "a rule is bound twice: {bound:?}"
    );
    assert_eq!(unique, adopted_rules());
}

/// Returns each crumbkit crate with a profile that a package of the
/// workspace names as a normal or build dependency, the packages chosen by
/// `keep`. A dev-dependency and a crate that only another crate brings in
/// do not count (KIT-7).
fn profiled_dependencies(keep: impl Fn(&str) -> bool) -> BTreeSet<String> {
    let output = Command::new(env!("CARGO"))
        .args([
            "metadata",
            "--format-version",
            "1",
            "--no-deps",
            "--offline",
        ])
        .current_dir(root())
        .output()
        .expect("cargo starts");
    assert!(output.status.success(), "{output:?}");
    let metadata: Value =
        serde_json::from_slice(&output.stdout).expect("cargo metadata prints JSON");
    metadata["packages"]
        .as_array()
        .expect("a packages array")
        .iter()
        .filter(|package| package["name"].as_str().is_some_and(&keep))
        .flat_map(|package| package["dependencies"].as_array().into_iter().flatten())
        .filter(|dependency| dependency["kind"].is_null() || dependency["kind"] == "build")
        .filter_map(|dependency| dependency["name"].as_str())
        .filter(|name| PROFILES.iter().any(|(profile, _)| profile == name))
        .map(str::to_owned)
        .collect()
}

#[test]
fn the_map_adopts_the_profile_of_each_crumbkit_crate_that_cargo_crumbkit_uses() {
    let profiles: BTreeSet<String> = strings(&document("crumbkit-standards.toml"), "profiles")
        .into_iter()
        .collect();
    assert_eq!(
        profiles,
        profiled_dependencies(|name| name == PROGRAM),
        "crumbkit-standards.toml's `profiles` names each crumbkit crate with a profile that \
         cargo-crumbkit names as a normal or build dependency"
    );
}

#[test]
fn a_kit_7_exception_records_each_profile_that_only_the_rest_of_the_workspace_brings() {
    let map = document("crumbkit-standards.toml");
    let profiles: BTreeSet<String> = strings(&map, "profiles").into_iter().collect();
    let left_out: BTreeSet<String> = profiled_dependencies(|_| true)
        .difference(&profiles)
        .cloned()
        .collect();
    let excepted = tables(&map, "exception")
        .into_iter()
        .find(|exception| string(exception, "rule") == "KIT-7");
    match excepted {
        Some(exception) => {
            assert!(
                !left_out.is_empty(),
                "the KIT-7 exception excuses nothing, because the workspace names no profiled \
                 crate that cargo-crumbkit does not"
            );
            let reason = string(exception, "reason");
            for crate_name in &left_out {
                assert!(
                    reason.contains(crate_name.as_str()),
                    "the KIT-7 exception's reason names {crate_name}, which the rest of the \
                     workspace names and the map leaves out: {reason}"
                );
            }
        }
        None => assert!(
            left_out.is_empty(),
            "the workspace names {left_out:?}, which the map leaves out without a KIT-7 exception"
        ),
    }
}

#[test]
fn every_binding_owner_and_exception_path_exists_and_every_exception_explains_itself() {
    let map = document("crumbkit-standards.toml");
    let bound: BTreeSet<String> = tables(&map, "binding")
        .into_iter()
        .map(|binding| string(binding, "rule").to_owned())
        .collect();
    let mut missing = Vec::new();
    for binding in tables(&map, "binding") {
        assert!(!strings(binding, "checks").is_empty(), "{binding}");
        assert!(!string(binding, "note").is_empty(), "{binding}");
        for owner in strings(binding, "owners") {
            if !root().join(&owner).exists() {
                missing.push(format!("{}: {owner}", string(binding, "rule")));
            }
        }
    }
    for exception in tables(&map, "exception") {
        let rule = string(exception, "rule");
        assert!(
            bound.contains(rule),
            "the exception to {rule} names a rule that the map binds"
        );
        for key in ["owner", "reason", "correction"] {
            assert!(!string(exception, key).is_empty(), "{rule}: {key}");
        }
        let paths = strings(exception, "paths");
        assert!(!paths.is_empty(), "the exception to {rule} names its paths");
        for path in paths {
            if !root().join(&path).exists() {
                missing.push(format!("{rule}: {path}"));
            }
        }
    }
    assert!(missing.is_empty(), "these files do not exist: {missing:?}");
}

/// Returns the `path` of each entry of the `disallowed-methods` and
/// `disallowed-types` lists of the clippy configuration `name`.
fn disallowed(name: &str) -> BTreeSet<String> {
    let config = document(name);
    ["disallowed-methods", "disallowed-types"]
        .into_iter()
        .flat_map(|key| tables(&config, key))
        .map(|entry| string(entry, "path").to_owned())
        .collect()
}

#[test]
fn clippy_toml_holds_each_entry_of_each_adopted_profiles_fragment() {
    let held = disallowed("clippy.toml");
    for profile in strings(&document("crumbkit-standards.toml"), "profiles") {
        let fragment = format!("baseline/clippy/{profile}.toml");
        if !root().join(&fragment).exists() {
            continue;
        }
        let wanted = disallowed(&fragment);
        let lacking: Vec<&String> = wanted.difference(&held).collect();
        assert!(
            lacking.is_empty(),
            "clippy.toml lacks {lacking:?} of {fragment}"
        );
    }
}

/// Returns the text of the job `name` of ci.yml, up to the comment that
/// opens the next job.
fn job<'a>(ci: &'a str, name: &str) -> &'a str {
    ci.split_once(&format!("\n  {name}:\n"))
        .and_then(|(_, rest)| rest.split("\n\n  # ").next())
        .unwrap_or_else(|| panic!("ci.yml has a `{name}` job"))
}

#[test]
fn the_standards_job_calls_trews_compliance_workflow_with_the_gate_on() {
    let ci = text(".github/workflows/ci.yml");
    let standards = job(&ci, "standards");
    assert!(
        standards.contains(&format!(
            "uses: crumbkit/trew/.github/workflows/compliance.yml@{TREW_V0_9_0} # v0.9.0"
        )),
        "the `standards` job calls trew's compliance workflow at v0.9.0: {standards}"
    );
    assert!(
        standards.contains("gate: true"),
        "the `standards` job turns the gate on: {standards}"
    );
    assert!(
        !standards.contains("if:"),
        "the `standards` job runs on every event: {standards}"
    );
    let gate = job(&ci, "gate");
    assert!(
        gate.contains(&format!(
            "needs: [lane, crumbkit, features, profiles, standards, {FILE_SIZE_JOB}, \
             {DOCS_TREE_JOB}]"
        )),
        "the gate waits for the `standards`, `file-size` and `docs-tree` jobs: {gate}"
    );
}

/// Returns the word after `marker` in `job`, such as the commit of a pin.
fn word_after<'a>(job: &'a str, marker: &str) -> &'a str {
    job.split_once(marker)
        .and_then(|(_, rest)| rest.split_whitespace().next())
        .unwrap_or_else(|| panic!("`{marker}` is followed by a word in: {job}"))
}

/// The release job's write-index must write the index that ci.yml's
/// standards job validates, so both run the same trew commit.
#[test]
fn the_release_job_writes_the_index_with_the_trew_commit_that_the_standards_job_runs() {
    let ci = text(".github/workflows/ci.yml");
    let release = text(".github/workflows/release.yml");
    let standards = word_after(
        job(&ci, "standards"),
        "uses: crumbkit/trew/.github/workflows/compliance.yml@",
    );
    let standards_map = word_after(
        job(&release, "standards-map"),
        "repository: crumbkit/trew\n          ref: ",
    );
    assert_eq!(
        standards_map, standards,
        "release.yml's standards-map job checks out the trew commit that ci.yml's standards job calls"
    );
}

#[test]
fn the_features_job_checks_each_feature_alone_on_every_event() {
    let ci = text(".github/workflows/ci.yml");
    let features = job(&ci, "features");
    assert!(
        features
            .contains("run: cargo hack clippy --locked --workspace --each-feature --all-targets"),
        "the `features` job runs clippy on each feature of each package alone: {features}"
    );
    assert!(
        !features.contains("\n    if:"),
        "the `features` job runs on every event: {features}"
    );
}

#[test]
fn standards_toml_declares_the_gates_suite_over_the_jobs_that_test_crumbkit() {
    let standards = document("standards.toml");
    let suites: Vec<(&str, Vec<String>, Vec<String>)> = tables(&standards, "suite")
        .into_iter()
        .map(|suite| {
            (
                string(suite, "name"),
                strings(suite, "groups"),
                strings(suite, "cases"),
            )
        })
        .collect();
    assert_eq!(
        suites,
        [(
            "gates",
            vec!["testing".to_owned()],
            GATES_CASES.map(str::to_owned).to_vec()
        )]
    );
}

#[test]
fn each_job_entry_judges_its_case_and_the_lane_s_entry_judges_the_lane_s_rules() {
    let standards = document("standards.toml");
    let entries: Vec<(&str, Vec<String>)> = tables(&standards, "job")
        .into_iter()
        .map(|entry| (string(entry, "name"), strings(entry, "judges")))
        .collect();
    let expected: Vec<(&str, Vec<String>)> = GATES_CASES
        .iter()
        .map(|case| {
            let rules: &[&str] = if *case == "lane" { &LANE_RULES } else { &[] };
            let judges: Vec<String> = rules
                .iter()
                .map(|rule| format!("crumbkit/{rule}"))
                .chain([format!("gates/{case}")])
                .collect();
            (*case, judges)
        })
        .chain([
            (UNMET_JOB, Vec::new()),
            (FILE_SIZE_JOB, vec!["repo-standards/REPO-12".to_owned()]),
        ])
        .collect();
    assert_eq!(
        entries, expected,
        "standards.toml has a `[[job]]` for each case of the suite `gates`, the `lane` job's \
         judging the lane's rules first, one for the `unmet` job that judges nothing, and one \
         for the `file-size` job that judges REPO-12"
    );
}

/// Every rule that crumbkit-standards.toml binds gets its result from one
/// place, the `lane` job's entry or the committed results file, so the page
/// reads each of them current when the jobs ran.
#[test]
fn every_bound_rule_gets_its_result_from_the_lane_or_the_unmet_results_file() {
    let judged: Vec<&str> = LANE_RULES.iter().chain(&UNMET_RULES).copied().collect();
    let unique: BTreeSet<String> = judged.iter().map(|rule| (*rule).to_owned()).collect();
    assert_eq!(
        judged.len(),
        unique.len(),
        "a rule is judged twice: {judged:?}"
    );
    let map = document("crumbkit-standards.toml");
    let bound: BTreeSet<String> = tables(&map, "binding")
        .into_iter()
        .map(|binding| string(binding, "rule").to_owned())
        .collect();
    assert_eq!(unique, bound);
}

/// A rule that cargo-crumbkit does not meet fails whatever the jobs'
/// results, so the compliance page shows it failing with a pointer at its
/// exception.
#[test]
fn the_unmet_results_file_fails_each_excepted_rule_that_no_job_checks() {
    let results: Value = serde_json::from_str(&text(UNMET_RESULTS))
        .unwrap_or_else(|error| panic!("{UNMET_RESULTS} is JSON: {error}"));
    let entries: Vec<Value> = UNMET_RULES
        .iter()
        .map(|rule| {
            serde_json::json!({
                "id": format!("crumbkit/{rule}"),
                "result": "fail",
                "output": "cargo-crumbkit does not meet this rule yet; the exception in \
                           crumbkit-standards.toml says why and what ends it"
            })
        })
        .collect();
    assert_eq!(
        results,
        serde_json::json!({"schema": "trew/results/v1", "rules": entries})
    );
    let map = document("crumbkit-standards.toml");
    let excepted: BTreeSet<&str> = tables(&map, "exception")
        .into_iter()
        .map(|exception| string(exception, "rule"))
        .collect();
    for rule in UNMET_RULES {
        assert!(
            excepted.contains(rule),
            "{UNMET_RESULTS} fails {rule}, which has no exception in crumbkit-standards.toml"
        );
    }
}

#[test]
fn the_unmet_job_uploads_the_committed_results_file_and_the_docs_tree_results_on_main() {
    let ci = text(".github/workflows/ci.yml");
    let unmet = job(&ci, UNMET_JOB);
    assert!(
        unmet.contains(&format!("    needs: [{DOCS_TREE_JOB}]\n")),
        "the `unmet` job waits for the `docs-tree` job: {unmet}"
    );
    for condition in MAIN_ONLY {
        assert!(
            unmet.contains(condition),
            "the `unmet` job runs only when {condition}: {unmet}"
        );
    }
    assert!(
        unmet.contains(&format!(
            "          name: {DOCS_TREE_JOB}\n          path: {DOCS_TREE_JOB}\n"
        )),
        "the `unmet` job downloads the `docs-tree` artifact: {unmet}"
    );
    assert!(
        unmet.contains(&format!("name: {REPORT_RESULTS}"))
            && unmet.contains(&format!(
                "path: |\n            {UNMET_RESULTS}\n            \
                 {DOCS_TREE_JOB}/docs-tree.json\n"
            ))
            && unmet.contains("if-no-files-found: error"),
        "the `unmet` job uploads {UNMET_RESULTS} and the docs-tree results as the artifact \
         `{REPORT_RESULTS}`: {unmet}"
    );
    assert!(
        !unmet.contains("run:"),
        "the `unmet` job runs no script: {unmet}"
    );
}

#[test]
fn the_compliance_job_reports_with_the_jobs_results_and_runs_every_day() {
    let ci = text(".github/workflows/ci.yml");
    let compliance = job(&ci, "compliance");
    assert!(
        compliance.contains(&format!(
            "    needs: [{}, {UNMET_JOB}, {FILE_SIZE_JOB}]\n",
            GATES_CASES.join(", ")
        )),
        "the `compliance` job runs after each case's job, the `unmet` job and the `file-size` \
         job: {compliance}"
    );
    for condition in MAIN_ONLY {
        assert!(
            compliance.contains(condition),
            "the `compliance` job runs only when {condition}: {compliance}"
        );
    }
    assert!(
        compliance.contains(&format!(
            "uses: crumbkit/trew/.github/workflows/compliance.yml@{TREW_V0_9_0} # v0.9.0"
        )) && compliance.contains("\n      needs: ${{ toJSON(needs) }}\n")
            && compliance.contains(&format!("\n      results-artifact: {REPORT_RESULTS}")),
        "the `compliance` job calls trew's compliance workflow at v0.9.0 with GitHub's `needs` \
         and the `unmet` job's artifact: {compliance}"
    );
    assert!(
        !compliance.contains("gate: true"),
        "the `compliance` job uploads the report: {compliance}"
    );
    assert!(
        ci.contains("  schedule:\n    - cron: \"43 6 * * *\"\n"),
        "ci.yml runs every day, so the newest report on main is at most a day old"
    );
}

/// The `docs-tree` job runs on every event without `gate`, so it uploads
/// its results in every run and fails only when the script cannot run. The
/// `standards` job waits for it and passes its artifact to `trew report
/// --gate`, so a pull request whose docs break REPO-6, REPO-8 or REPO-9
/// fails `standards` and with it the gate. The job has no condition: the
/// `standards` job runs on every event and needs its artifact, so a run
/// started by hand on another branch still passes the gate.
#[test]
fn the_docs_tree_job_runs_on_every_event_and_the_standards_job_gates_on_its_results() {
    let commit = string(&document("standards/repo-standards.toml"), "commit").to_owned();
    let ci = text(".github/workflows/ci.yml");
    let docs_tree = job(&ci, DOCS_TREE_JOB);
    assert!(
        docs_tree.contains(&format!(
            "uses: crumbkit/standards/.github/workflows/docs-tree.yml@{commit}\n    with:\n      \
             gate: false"
        )),
        "the `docs-tree` job calls docs-tree.yml at the commit the index names, with `gate: \
         false`: {docs_tree}"
    );
    assert!(
        !docs_tree.contains("if:"),
        "the `docs-tree` job runs on every event: {docs_tree}"
    );
    let standards = job(&ci, "standards");
    assert!(
        standards.contains(&format!("    needs: [{DOCS_TREE_JOB}]\n"))
            && standards.contains(&format!("\n      results-artifact: {DOCS_TREE_JOB}\n"))
            && standards.contains("\n      gate: true"),
        "the `standards` job waits for the `docs-tree` job and gates on its artifact: \
         {standards}"
    );
}

/// trew cannot judge REPO-5, so standards.toml holds the review of the pull
/// request that bound it, which stays in date for a year.
#[test]
fn standards_toml_holds_a_review_of_repo_5_that_stays_in_date_for_a_year() {
    let standards = document("standards.toml");
    let reviews: Vec<[&str; 4]> = tables(&standards, "review")
        .into_iter()
        .map(|review| {
            [
                string(review, "rule"),
                string(review, "by"),
                string(review, "on"),
                string(review, "max_age_days"),
            ]
        })
        .collect();
    assert_eq!(
        reviews,
        [[
            "repo-standards/REPO-5",
            "the review report of the pull request that bound REPO-5 to REPO-9",
            "2026-12-31",
            "365",
        ]]
    );
}

/// DOCS.md at the root indexes the docs, and AGENTS.md links it.
#[test]
fn agents_md_links_docs_md_which_replaces_docs_readme_md_as_the_index() {
    assert!(
        text("AGENTS.md").contains("[DOCS.md](DOCS.md)"),
        "AGENTS.md links DOCS.md"
    );
    assert!(root().join("DOCS.md").exists(), "DOCS.md exists");
    assert!(
        !root().join("docs/README.md").exists(),
        "DOCS.md replaces docs/README.md"
    );
}

#[test]
fn no_job_or_script_of_crumbkit_writes_a_results_file() {
    let ci = text(".github/workflows/ci.yml");
    assert!(
        !ci.contains("\n  results:\n"),
        "ci.yml has no `results` job that writes a results file"
    );
    assert!(
        !ci.contains("compliance-results"),
        "ci.yml names no results script or artifact"
    );
    assert!(
        !root()
            .join(".github/scripts/compliance-results.sh")
            .exists(),
        "trew's `results from-jobs` takes the place of .github/scripts/compliance-results.sh"
    );
}

/// REPO-2, REPO-3 and REPO-4 are bound to .github/dependabot.yml, REPO-5
/// to a review, REPO-6 to REPO-9 to DOCS.md and the docs tree, REPO-10 and
/// REPO-11 to secrets.toml, and REPO-11 also to the script that replaces the
/// release App's key.
#[test]
fn repo_standards_toml_binds_its_rules_to_agents_md_dependabot_yml_docs_md_ci_and_secrets_toml() {
    let map = document("repo-standards.toml");
    assert_eq!(string(&map, "schema"), "repo-standards/adoption/v1");
    let bindings: Vec<(&str, Vec<String>)> = tables(&map, "binding")
        .into_iter()
        .map(|binding| (string(binding, "rule"), strings(binding, "owners")))
        .collect();
    assert_eq!(
        bindings,
        [
            ("REPO-1", vec!["AGENTS.md".to_owned()]),
            ("REPO-2", vec![".github/dependabot.yml".to_owned()]),
            ("REPO-3", vec![".github/dependabot.yml".to_owned()]),
            ("REPO-4", vec![".github/dependabot.yml".to_owned()]),
            (
                "REPO-5",
                vec!["whoever merges a Dependabot security-update pull request".to_owned()]
            ),
            ("REPO-6", vec!["DOCS.md".to_owned(), "AGENTS.md".to_owned()]),
            ("REPO-7", vec!["DOCS.md".to_owned()]),
            ("REPO-8", vec!["DOCS.md".to_owned(), "docs/".to_owned()]),
            ("REPO-9", vec!["DOCS.md".to_owned(), "docs/".to_owned()]),
            ("REPO-12", vec![".github/workflows/ci.yml".to_owned()]),
            ("REPO-10", vec!["secrets.toml".to_owned()]),
            (
                "REPO-11",
                vec![
                    "secrets.toml".to_owned(),
                    "scripts/rotate-release-key".to_owned()
                ]
            ),
        ]
    );
}

/// The repo-standards index reads its rules and its groups from one commit
/// of crumbkit/standards. The crumbkit index's `groups_commit` can name an
/// older commit, because release.yml's standards-map job moves that index
/// only with a crumbkit release; `trew validate` then warns that the set
/// has no one commit, and passes.
#[test]
fn the_repo_standards_index_reads_its_rules_and_groups_from_one_commit() {
    let repo = document("standards/repo-standards.toml");
    assert_eq!(string(&repo, "standard"), "repo-standards");
    assert_eq!(string(&repo, "source"), "crumbkit/standards");
    assert_eq!(string(&repo, "commit"), string(&repo, "groups_commit"));
}

/// The `file-size` job runs on each pull request and in each run on main,
/// the schedule included, and its condition also admits merge-queue runs,
/// as file-size.yml's header shows its callers.
#[test]
fn the_file_size_job_runs_the_standards_commit_that_the_index_names_on_pull_requests_and_main() {
    let commit = string(&document("standards/repo-standards.toml"), "commit").to_owned();
    let ci = text(".github/workflows/ci.yml");
    let file_size = job(&ci, FILE_SIZE_JOB);
    assert!(
        file_size.contains(&format!(
            "uses: crumbkit/standards/.github/workflows/file-size.yml@{commit}"
        )),
        "the `file-size` job calls file-size.yml at the commit the index names: {file_size}"
    );
    assert!(
        file_size.contains(
            "    if: github.event_name == 'pull_request' || github.event_name == 'merge_group' \
             || github.ref == 'refs/heads/main'\n"
        ),
        "the `file-size` job's condition admits pull requests, merge-queue runs and runs on \
         main: {file_size}"
    );
}
