//! Tests for the command line and for the repository itself.
//!
//! The tests build each `ADR-` citation with `format!`, so this file contains
//! no citation of its own for the repository check to find.

use clap::{CommandFactory, Parser};

use super::{Cli, Scope, read_files};
use crate::check::{self, File, History, Selection, Violation};

mod rotate_release_key;

fn parse(args: &[&str]) -> Result<Cli, clap::Error> {
    Cli::try_parse_from(std::iter::once("xtask").chain(args.iter().copied()))
}

#[test]
fn the_command_line_definition_is_valid() {
    Cli::command().debug_assert();
}

#[test]
fn check_alone_selects_every_check() {
    assert_eq!(parse(&["check"]).unwrap(), Cli::Check { scope: None });
}

#[test]
fn check_docs_selects_only_the_docs_check() {
    assert_eq!(
        parse(&["check", "docs"]).unwrap(),
        Cli::Check {
            scope: Some(Scope::Docs)
        }
    );
}

#[test]
fn ci_time_selects_the_ci_time_check() {
    assert_eq!(parse(&["ci-time"]).unwrap(), Cli::CiTime);
}

#[test]
fn run_time_selects_the_run_time_check() {
    assert_eq!(parse(&["run-time"]).unwrap(), Cli::RunTime);
}

#[test]
fn users_selects_the_users_check() {
    assert_eq!(parse(&["users"]).unwrap(), Cli::Users);
}

#[test]
fn the_committed_users_toml_parses() {
    let path = std::path::Path::new(super::ROOT).join(crate::users::REGISTER);
    let register = std::fs::read_to_string(path).unwrap();
    crate::users::parse(&register).unwrap();
}

#[test]
fn standards_map_takes_the_trew_and_standards_checkouts() {
    assert_eq!(
        parse(&["standards-map", "--trew", "t", "--standards", "s"]).unwrap(),
        Cli::StandardsMap {
            trew: "t".into(),
            standards: "s".into(),
        }
    );
}

#[test]
fn any_other_command_line_is_refused() {
    assert!(parse(&[]).is_err());
    assert!(parse(&["docs"]).is_err());
    assert!(parse(&["check", "rust"]).is_err());
    assert!(parse(&["check", "docs", "extra"]).is_err());
    assert!(parse(&["ci-time", "extra"]).is_err());
    assert!(parse(&["run-time", "extra"]).is_err());
    assert!(parse(&["users", "extra"]).is_err());
    assert!(parse(&["standards-map"]).is_err());
    assert!(parse(&["standards-map", "--trew", "t"]).is_err());
}

#[test]
fn the_repository_passes_every_check() {
    let files = read_files().unwrap();

    assert_eq!(check::run(Selection::All, &files, &History::default()), []);
}

/// Returns the repository's file at `path` from `files`.
fn file_at<'a>(files: &'a mut [File], path: &str) -> &'a mut File {
    files
        .iter_mut()
        .find(|file| file.path == path)
        .unwrap_or_else(|| panic!("read_files did not return {path}"))
}

#[test]
fn a_stale_citation_in_a_toml_file_is_reported() {
    let mut files = read_files().unwrap();
    let stale = format!("# See ADR-{:04}.\n", 9999);
    file_at(&mut files, "Cargo.toml").contents.push_str(&stale);

    assert_eq!(
        check::run(Selection::Docs, &files, &History::default()),
        [Violation::UnknownRecord {
            path: "Cargo.toml".to_owned(),
            number: 9999,
        }]
    );
}

#[test]
fn a_node_link_to_a_tracked_json_or_toml_file_is_not_broken() {
    let mut files = read_files().unwrap();
    let links = "\n[A schema](../../crates/crumbkit-usage/schemas/usage-v1.json) \
                 and [the lint settings](../../clippy.toml).\n";
    file_at(&mut files, "docs/decisions/README.md")
        .contents
        .push_str(links);

    assert_eq!(check::run(Selection::Docs, &files, &History::default()), []);
}

/// Tests of `.github/scripts/compliance-results.sh`, which CI's `results` job
/// runs to turn the results of the jobs that test crumbkit into the results
/// file of the suite `gates` in `standards.toml`, and into the results of the
/// rules of crumbkit's standard that the `lane` job checks. They run the
/// script with `sh`, so they run on Unix only.
#[cfg(unix)]
#[expect(
    clippy::disallowed_methods,
    reason = "the tests run the script with sh, as CI's results job does; each run ends by itself and has no deadline of its own (KIT-PROC-1)"
)]
mod compliance_results {
    use std::process::Command;

    use super::super::ROOT;

    /// The script's exit code, standard output and standard error.
    struct Run {
        code: Option<i32>,
        stdout: String,
        stderr: String,
    }

    fn results(args: &[&str]) -> Run {
        let output = Command::new("sh")
            .arg(format!("{ROOT}/.github/scripts/compliance-results.sh"))
            .args(args)
            .output()
            .expect("sh runs");
        Run {
            code: output.status.code(),
            stdout: String::from_utf8(output.stdout).expect("stdout is UTF-8"),
            stderr: String::from_utf8(output.stderr).expect("stderr is UTF-8"),
        }
    }

    /// The results file the script prints for these entries, in order.
    fn document(entries: &[&str]) -> String {
        format!(
            "{{\n  \"schema\": \"trew/results/v1\",\n  \"rules\": [\n{}\n  ]\n}}\n",
            entries
                .iter()
                .map(|entry| format!("    {entry}"))
                .collect::<Vec<_>>()
                .join(",\n")
        )
    }

    fn pass(job: &str) -> String {
        format!(r#"{{"id": "gates/{job}", "result": "pass"}}"#)
    }

    /// The rules of crumbkit's standard that the `lane` job checks, in the
    /// order the script prints them. The shared lane's clippy and tests run
    /// every check that `crumbkit-standards.toml` binds to each of them.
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

    /// The entries of `LANE_RULES` when the `lane` job passed.
    fn lane_rules_pass() -> Vec<String> {
        LANE_RULES
            .iter()
            .map(|rule| format!(r#"{{"id": "crumbkit/{rule}", "result": "pass"}}"#))
            .collect()
    }

    /// The entries of `LANE_RULES` when the `lane` job failed.
    fn lane_rules_fail() -> Vec<String> {
        LANE_RULES
            .iter()
            .map(|rule| {
                format!(
                    r#"{{"id": "crumbkit/{rule}", "result": "fail", "output": "the lane job failed; its log in this workflow run says why"}}"#
                )
            })
            .collect()
    }

    /// The entries of `LANE_RULES` when the `lane` job was cancelled.
    fn lane_rules_cancelled() -> Vec<String> {
        LANE_RULES
            .iter()
            .map(|rule| {
                format!(
                    r#"{{"id": "crumbkit/{rule}", "result": "not_run", "code": "crumbkit::gates::cancelled", "message": "The lane job was cancelled, so this run did not judge it."}}"#
                )
            })
            .collect()
    }

    /// The rules that `crumbkit-standards.toml` binds, read from the `rule`
    /// key of each `[[binding]]` table.
    fn bound_rules() -> std::collections::BTreeSet<String> {
        let map = std::fs::read_to_string(format!("{ROOT}/crumbkit-standards.toml"))
            .expect("crumbkit's adoption map is readable");
        let mut in_binding = false;
        let mut rules = std::collections::BTreeSet::new();
        for line in map.lines() {
            if line.starts_with('[') {
                in_binding = line == "[[binding]]";
            } else if in_binding
                && let Some(rule) = line
                    .strip_prefix("rule = \"")
                    .and_then(|rest| rest.strip_suffix('"'))
            {
                rules.insert(rule.to_owned());
            }
        }
        rules
    }

    /// The rules that `crumbkit-standards.toml` binds and excepts because
    /// cargo-crumbkit does not meet them yet, so no job checks them, in the
    /// order the script prints them.
    const UNMET_RULES: [&str; 3] = ["KIT-8", "KIT-USE-1", "KIT-USE-2"];

    /// The entries of `UNMET_RULES`, which fail whatever the jobs' results.
    fn unmet_rules_fail() -> Vec<String> {
        UNMET_RULES
            .iter()
            .map(|rule| {
                format!(
                    r#"{{"id": "crumbkit/{rule}", "result": "fail", "output": "cargo-crumbkit does not meet this rule yet; the exception in crumbkit-standards.toml says why and what ends it"}}"#
                )
            })
            .collect()
    }

    /// The results file of `lane_rules`, then the entries of `UNMET_RULES`,
    /// then the `gates` entries.
    fn document_with(lane_rules: &[String], gates: &[&str]) -> String {
        let unmet = unmet_rules_fail();
        let entries: Vec<&str> = lane_rules
            .iter()
            .chain(&unmet)
            .map(String::as_str)
            .chain(gates.iter().copied())
            .collect();
        document(&entries)
    }

    fn assert_refused(run: &Run, message: &str) {
        assert_eq!(run.code, Some(2), "stderr: {}", run.stderr);
        assert_eq!(run.stdout, "");
        assert!(
            run.stderr.contains(message),
            "stderr {:?} lacks {message:?}",
            run.stderr
        );
    }

    const EVERY_JOB_PASSED: [&str; 5] = [
        "lane=success",
        "crumbkit=success",
        "features=success",
        "profiles=success",
        "macos=success",
    ];

    #[test]
    fn every_passed_job_passes_its_case() {
        let run = results(&EVERY_JOB_PASSED);

        assert_eq!(run.code, Some(0), "stderr: {}", run.stderr);
        assert_eq!(
            run.stdout,
            document_with(
                &lane_rules_pass(),
                &[
                    &pass("lane"),
                    &pass("crumbkit"),
                    &pass("features"),
                    &pass("profiles"),
                    &pass("macos"),
                ]
            )
        );
    }

    #[test]
    fn a_failed_job_fails_its_case() {
        let run = results(&[
            "macos=success",
            "features=success",
            "profiles=success",
            "crumbkit=failure",
            "lane=success",
        ]);

        assert_eq!(run.code, Some(0), "stderr: {}", run.stderr);
        assert_eq!(
            run.stdout,
            document_with(
                &lane_rules_pass(),
                &[
                    &pass("lane"),
                    r#"{"id": "gates/crumbkit", "result": "fail", "output": "the crumbkit job failed; its log in this workflow run says why"}"#,
                    &pass("features"),
                    &pass("profiles"),
                    &pass("macos"),
                ]
            )
        );
    }

    #[test]
    fn a_failed_lane_fails_the_rules_it_checks() {
        let run = results(&[
            "lane=failure",
            "crumbkit=success",
            "features=success",
            "profiles=success",
            "macos=success",
        ]);

        assert_eq!(run.code, Some(0), "stderr: {}", run.stderr);
        assert_eq!(
            run.stdout,
            document_with(
                &lane_rules_fail(),
                &[
                    r#"{"id": "gates/lane", "result": "fail", "output": "the lane job failed; its log in this workflow run says why"}"#,
                    &pass("crumbkit"),
                    &pass("features"),
                    &pass("profiles"),
                    &pass("macos"),
                ]
            )
        );
    }

    /// Every rule that `crumbkit-standards.toml` binds gets a result, so the
    /// page reads each of them current when the jobs ran. A rule bound
    /// without a job to check it, or a result for a rule that the map does
    /// not bind, fails this test.
    #[test]
    fn every_bound_rule_gets_a_result() {
        let expected = bound_rules();

        let run = results(&EVERY_JOB_PASSED);
        assert_eq!(run.code, Some(0), "stderr: {}", run.stderr);
        let judged: std::collections::BTreeSet<String> = run
            .stdout
            .lines()
            .filter_map(|line| line.trim().strip_prefix(r#"{"id": "crumbkit/"#))
            .filter_map(|rest| rest.split('"').next())
            .map(str::to_owned)
            .collect();
        assert_eq!(judged, expected);
    }

    /// A rule that cargo-crumbkit does not meet fails even when every job
    /// passed, so the compliance page shows it failing and not current.
    #[test]
    fn a_rule_that_the_map_excepts_with_no_check_fails_when_every_job_passed() {
        let run = results(&EVERY_JOB_PASSED);

        assert_eq!(run.code, Some(0), "stderr: {}", run.stderr);
        for entry in unmet_rules_fail() {
            assert!(run.stdout.contains(&entry), "{} lacks {entry}", run.stdout);
        }
    }

    #[test]
    fn a_cancelled_or_skipped_job_leaves_its_case_not_run() {
        let run = results(&[
            "lane=cancelled",
            "crumbkit=skipped",
            "features=success",
            "profiles=success",
            "macos=success",
        ]);

        assert_eq!(run.code, Some(0), "stderr: {}", run.stderr);
        assert_eq!(
            run.stdout,
            document_with(
                &lane_rules_cancelled(),
                &[
                    r#"{"id": "gates/lane", "result": "not_run", "code": "crumbkit::gates::cancelled", "message": "The lane job was cancelled, so this run did not judge it."}"#,
                    r#"{"id": "gates/crumbkit", "result": "not_run", "code": "crumbkit::gates::skipped", "message": "The crumbkit job was skipped, so this run did not judge it."}"#,
                    &pass("features"),
                    &pass("profiles"),
                    &pass("macos"),
                ]
            )
        );
    }

    /// GitHub documents `needs.<job>.result` as success, failure, cancelled
    /// or skipped, but it passed `abandoned` for a cancelled `macos` job on
    /// main, so the script leaves that case not run as it does a cancelled
    /// one.
    #[test]
    fn an_abandoned_job_leaves_its_case_not_run() {
        let run = results(&[
            "lane=success",
            "crumbkit=success",
            "features=success",
            "profiles=success",
            "macos=abandoned",
        ]);

        assert_eq!(run.code, Some(0), "stderr: {}", run.stderr);
        assert_eq!(
            run.stdout,
            document_with(
                &lane_rules_pass(),
                &[
                    &pass("lane"),
                    &pass("crumbkit"),
                    &pass("features"),
                    &pass("profiles"),
                    r#"{"id": "gates/macos", "result": "not_run", "code": "crumbkit::gates::abandoned", "message": "The macos job was abandoned, so this run did not judge it."}"#,
                ]
            )
        );
    }

    #[test]
    fn a_job_that_is_not_a_case_is_refused() {
        let mut args = EVERY_JOB_PASSED.to_vec();
        args.push("gate=success");

        assert_refused(
            &results(&args),
            "the job 'gate' is not a case of the suite gates; the cases are: lane crumbkit features profiles macos",
        );
    }

    #[test]
    fn two_jobs_in_one_argument_are_refused() {
        assert_refused(
            &results(&["lane crumbkit=success", "profiles=success", "macos=success"]),
            "the job 'lane crumbkit' is not a case of the suite gates",
        );
    }

    #[test]
    fn an_unknown_result_is_refused() {
        assert_refused(
            &results(&[
                "lane=success",
                "crumbkit=neutral",
                "features=success",
                "profiles=success",
                "macos=success",
            ]),
            "the job 'crumbkit' has the result 'neutral'",
        );
    }

    #[test]
    fn a_missing_job_is_refused() {
        assert_refused(
            &results(&EVERY_JOB_PASSED[..4]),
            "the job 'macos' has no result; give macos=<result>",
        );
    }

    #[test]
    fn a_job_given_twice_is_refused() {
        let mut args = EVERY_JOB_PASSED.to_vec();
        args.push("crumbkit=failure");

        assert_refused(&results(&args), "the job 'crumbkit' is given twice");
    }

    #[test]
    fn an_argument_without_a_result_is_refused() {
        assert_refused(
            &results(&[
                "lane=success",
                "crumbkit",
                "features=success",
                "profiles=success",
                "macos=success",
            ]),
            "the argument 'crumbkit' is not <job>=<result>",
        );
    }
}
