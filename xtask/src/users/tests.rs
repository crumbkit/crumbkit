//! Tests for the users register: its parser, the judgement of each feature
//! and the report, and one lookup of a repository cloned over `file://`.

use jiff::civil::{Date, date};

use super::{Lookup, Report, State, judge, parse};

/// The day the tests judge on.
const TODAY: Date = date(2026, 12, 24);

/// 61 days before [`TODAY`], one day past the wait.
const OLD: &str = "2026-10-24";

/// 60 days before [`TODAY`], the last day of the wait.
const NEW: &str = "2026-10-25";

/// Returns a register with one feature added on `added` with `users`, and
/// with `extra` appended to its table.
fn register(added: &str, users: &[&str], extra: &str) -> String {
    let users = users
        .iter()
        .map(|user| format!("{user:?}"))
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "[[feature]]\nitem = \"Leaf::notes\"\nsearch = \".notes(\"\nadded = \"{added}\"\n\
         users = [{users}]\n{extra}"
    )
}

/// Parses a one-feature register and judges it with `uses` of its users
/// found and the rest without a match.
fn judged(added: &str, users: &[&str], found: usize, extra: &str) -> State {
    let features = parse(&register(added, users, extra)).unwrap();
    let lookups = users
        .iter()
        .enumerate()
        .map(|(n, user)| {
            let lookup = if n < found {
                Lookup::Uses
            } else {
                Lookup::NoMatch
            };
            ((*user).to_owned(), lookup)
        })
        .collect();
    judge(&features[0], TODAY, lookups).state
}

#[test]
fn a_feature_with_one_using_repository_after_61_days_is_short_and_fails() {
    let features = parse(&register(OLD, &["acme/one"], "")).unwrap();
    let judged = judge(&features[0], TODAY, vec![("acme/one".into(), Lookup::Uses)]);
    assert_eq!(judged.state, State::Short);
    assert!(!Report(vec![judged]).passes());
}

#[test]
fn a_feature_with_two_using_repositories_after_61_days_passes() {
    let state = judged(OLD, &["acme/one", "acme/two"], 2, "");
    assert_eq!(state, State::Met);
}

#[test]
fn a_feature_with_one_using_repository_and_a_reason_passes() {
    let state = judged(
        OLD,
        &["acme/one"],
        1,
        "reason = \"A private tool uses it.\"\n",
    );
    assert_eq!(state, State::Excused);
}

#[test]
fn a_blank_reason_is_refused() {
    assert!(parse(&register(OLD, &["acme/one"], "reason = \"  \"\n")).is_err());
}

#[test]
fn a_feature_60_days_old_with_one_user_is_waiting_and_passes() {
    assert_eq!(judged(NEW, &["acme/one"], 1, ""), State::Waiting);
}

#[test]
fn a_feature_61_days_old_is_judged() {
    assert_eq!(judged(OLD, &["acme/one"], 1, ""), State::Short);
}

#[test]
fn a_named_repository_without_a_match_does_not_count() {
    assert_eq!(judged(OLD, &["acme/one", "acme/two"], 1, ""), State::Short);
}

#[test]
fn a_repository_that_could_not_be_cloned_is_named_and_does_not_count() {
    let features = parse(&register(OLD, &["acme/one", "acme/gone"], "")).unwrap();
    let lookups = vec![
        ("acme/one".into(), Lookup::Uses),
        ("acme/gone".into(), Lookup::NotCloned),
    ];
    let judged = judge(&features[0], TODAY, lookups);
    assert_eq!(judged.state, State::Short);
    let report = Report(vec![judged]).to_string();
    assert!(
        report.contains("acme/gone: could not be cloned"),
        "{report}"
    );
}

#[test]
fn crumbkit_itself_is_refused_as_a_user() {
    let error = parse(&register(OLD, &["acme/one", "crumbkit/crumbkit"], "")).unwrap_err();
    assert!(error.contains("crumbkit/crumbkit"), "{error}");
}

#[test]
fn a_repository_named_twice_is_refused() {
    let error = parse(&register(OLD, &["acme/one", "acme/one"], "")).unwrap_err();
    assert!(error.contains("acme/one"), "{error}");
}

#[test]
fn an_unknown_key_such_as_reasons_is_refused() {
    let error = parse(&register(OLD, &["acme/one"], "reasons = \"typo\"\n")).unwrap_err();
    assert!(error.contains("reasons"), "{error}");
}

#[test]
fn an_invalid_added_date_is_refused() {
    let error = parse(&register("2026-02-30", &["acme/one"], "")).unwrap_err();
    assert!(error.contains("2026-02-30"), "{error}");
}

#[test]
fn a_user_that_is_not_an_owner_and_a_name_is_refused() {
    for user in ["acme", "acme/one/two", "-c/x", "acme/one two", "../one"] {
        assert!(parse(&register(OLD, &[user], "")).is_err(), "{user}");
    }
}

#[test]
fn an_empty_register_passes_and_says_no_features_are_recorded() {
    let features = parse("# No features yet.\n").unwrap();
    assert_eq!(features, []);
    let report = Report(Vec::new());
    assert!(report.passes());
    assert_eq!(report.to_string(), "users: no features are recorded\n");
}

#[test]
fn the_report_names_each_short_feature_with_its_age_and_missing_repositories() {
    let features = parse(&register(OLD, &["acme/one", "acme/two"], "")).unwrap();
    let lookups = vec![
        ("acme/one".into(), Lookup::Uses),
        ("acme/two".into(), Lookup::NoMatch),
    ];
    let report = Report(vec![judge(&features[0], TODAY, lookups)]).to_string();
    assert_eq!(
        report,
        "Leaf::notes: 61 days, 1 of 2 users found, short\n  \
         acme/two: no .rs file holds \".notes(\"\n"
    );
}

#[cfg(unix)]
#[expect(
    clippy::disallowed_methods,
    reason = "the test builds temporary repositories with git and writes their files; each git run ends by itself and has no deadline of its own (KIT-PROC-1)"
)]
mod lookup {
    //! One lookup of a repository that a test makes and clones over
    //! `file://`, so the test needs no network.

    use std::fs;
    use std::path::Path;
    use std::process::Command;

    use super::super::Lookup;
    use super::super::run::lookup;

    /// Runs git with `args` in `dir` and panics when it fails.
    fn git(dir: &Path, args: &[&str]) {
        let status = Command::new("git")
            .args([
                "-c",
                "user.name=test",
                "-c",
                "user.email=test@example.invalid",
            ])
            .args([
                "-c",
                "commit.gpgsign=false",
                "-c",
                "init.defaultBranch=main",
            ])
            .args(args)
            .current_dir(dir)
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?} failed");
    }

    #[test]
    fn a_match_in_a_rust_file_counts_and_a_match_in_markdown_does_not() {
        let temp = tempfile::tempdir().unwrap();
        for (name, file, text) in [
            ("rust", "src/main.rs", "fn main() { leaf.notes(\"x\"); }\n"),
            ("markdown", "README.md", "Call `leaf.notes(\"x\")`.\n"),
        ] {
            let repo = temp.path().join("origin/acme").join(name);
            fs::create_dir_all(repo.join("src")).unwrap();
            fs::write(repo.join(file), text).unwrap();
            git(&repo, &["init", "--quiet"]);
            git(&repo, &["add", "."]);
            git(&repo, &["commit", "--quiet", "-m", "x"]);
        }
        let base = format!("file://{}", temp.path().join("origin").display());
        let clones = temp.path().join("clones");
        fs::create_dir_all(&clones).unwrap();

        let rust = lookup(&base, &clones, "acme/rust", ".notes(").unwrap();
        let markdown = lookup(&base, &clones, "acme/markdown", ".notes(").unwrap();
        let missing = lookup(&base, &clones, "acme/missing", ".notes(").unwrap();

        assert_eq!(rust, Lookup::Uses);
        assert_eq!(markdown, Lookup::NoMatch);
        assert_eq!(missing, Lookup::NotCloned);
    }
}
