//! Tests of `scripts/rotate-release-key`, which replaces the release App's
//! private key. Each test runs the script with `sh` and a stand-in `gh`
//! first on `PATH`, `rotate_release_key/gh`, which serves invented answers
//! for crumbkit/crumbkit and crumbkit/starmap and logs every command line.
//! The stand-in needs `jq`, as gh's `--jq` does. The tests run on Unix only.

#![cfg(unix)]
#![expect(
    clippy::disallowed_methods,
    reason = "the tests write the stand-in's answers, read PATH and run the script with sh, as the owner does; each run ends by itself and has no deadline of its own (KIT-PROC-1)"
)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use super::super::ROOT;

/// The stand-in for gh.
const GH: &str = include_str!("rotate_release_key/gh");

/// The value of the invented key, which must never reach the log, standard
/// output or standard error.
/// It is written in base64's alphabet, as a key's body is.
const CANARY: &str = "CANARYKEYBODY4f2b9c";

/// The error text the stand-in prints when a call fails, which must never
/// reach standard output or standard error.
const GH_CANARY: &str = "CANARY-GH-ERROR-7d1e";

const REPOS: [&str; 2] = ["crumbkit_crumbkit", "crumbkit_starmap"];

/// The answer to `gh run view --json jobs`: a pull-request job with this
/// conclusion whose App token step has this conclusion.
fn jobs(job: &str, token_step: &str) -> String {
    format!(
        r#"{{"jobs": [
  {{"name": "shapes", "databaseId": 11, "conclusion": "success", "steps": []}},
  {{"name": "pull-request", "databaseId": 9001, "conclusion": "{job}", "steps": [
    {{"name": "Run actions/checkout@3d3c42e5", "conclusion": "success"}},
    {{"name": "Run actions/create-github-app-token@f418cff3", "conclusion": "{token_step}"}}
  ]}}
]}}"#
    )
}

/// The answer to `gh run list` for run 101 of commit aaaa1111 with this
/// status, created this many hours ago.
fn runs(status: &str, hours_ago: i64) -> String {
    let created =
        jiff::Timestamp::from_second(jiff::Timestamp::now().as_second() - hours_ago * 3600)
            .unwrap()
            .strftime("%Y-%m-%dT%H:%M:%SZ")
            .to_string();
    format!(
        r#"[{{"databaseId": 101, "headSha": "aaaa1111", "status": "{status}", "attempt": 1, "createdAt": "{created}"}}]"#
    )
}

/// The marker line of a PEM block, built from parts so that no line of this
/// file looks like a key to a secret scanner.
fn marker(edge: &str, kind: &str) -> String {
    let dashes = "-----";
    format!("{dashes}{edge} {kind}{dashes}")
}

/// A PEM file of this kind whose body is these lines.
fn pem(kind: &str, body: &[&str]) -> String {
    let mut text = marker("BEGIN", kind) + "\n";
    for line in body {
        text.push_str(line);
        text.push('\n');
    }
    text + &marker("END", kind) + "\n"
}

/// A temporary folder with the stand-in, its answers and a key file. Each
/// repository's newest release run is run 101, finished a day ago, of main's
/// newest commit, and every attempt of its pull-request job succeeds. No
/// repository or environment holds a secret.
struct Stage {
    dir: tempfile::TempDir,
}

impl Stage {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let bin = dir.path().join("bin");
        fs::create_dir_all(&bin).unwrap();
        fs::create_dir_all(dir.path().join("gh-config")).unwrap();
        fs::write(bin.join("gh"), GH).unwrap();
        fs::set_permissions(bin.join("gh"), fs::Permissions::from_mode(0o755)).unwrap();
        let stage = Stage { dir };
        for repo in REPOS {
            stage.write(&format!("{repo}/commit.json"), r#"{"sha": "aaaa1111"}"#);
            stage.write(&format!("{repo}/runs.json"), &runs("completed", 24));
            stage.write(
                &format!("{repo}/actions_secrets.json"),
                r#"{"total_count": 0, "secrets": []}"#,
            );
            stage.write(
                &format!("{repo}/environments.json"),
                r#"{"total_count": 0, "environments": []}"#,
            );
            stage.write(&format!("{repo}/jobs.json"), &jobs("success", "success"));
            stage.write(&format!("{repo}/attempt"), "1");
        }
        stage.write("key.pem", &pem("RSA PRIVATE KEY", &[CANARY, "QUJD"]));
        stage
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join("stub").join(name)
    }

    /// Writes one of the stand-in's files, under `stub/`.
    fn write(&self, name: &str, contents: &str) {
        let path = self.path(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, contents).unwrap();
    }

    /// Every command line the stand-in received, in order.
    fn log(&self) -> String {
        fs::read_to_string(self.path("log")).unwrap_or_default()
    }

    /// Runs the script with these arguments and this standard input.
    fn run(&self, args: &[&str], input: &str) -> Run {
        self.run_with(args, input, &[])
    }

    /// Runs the script as `run` does, with these variables set as well.
    fn run_with(&self, args: &[&str], input: &str, vars: &[(&str, &str)]) -> Run {
        let path = format!(
            "{}:{}",
            self.dir.path().join("bin").display(),
            std::env::var("PATH").unwrap()
        );
        let mut child = Command::new("sh")
            .arg(format!("{ROOT}/scripts/rotate-release-key"))
            .args(args)
            .current_dir(self.path(""))
            .env("PATH", path)
            .env("STUB_DIR", self.path(""))
            .env("GH_CONFIG_DIR", self.dir.path().join("gh-config"))
            .env_remove("GH_TOKEN")
            .env_remove("GITHUB_TOKEN")
            .env("ROTATE_POLL_SECONDS", "1")
            .env("ROTATE_TIMEOUT_SECONDS", "5")
            .envs(vars.iter().copied())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("sh starts");
        {
            use std::io::Write as _;
            let mut stdin = child.stdin.take().unwrap();
            // A script that refuses to start exits before it reads its
            // input, and the write then meets a closed pipe.
            match stdin.write_all(input.as_bytes()) {
                Err(error) if error.kind() == std::io::ErrorKind::BrokenPipe => {}
                other => other.unwrap(),
            }
        }
        let output = child.wait_with_output().expect("sh runs");
        Run {
            code: output.status.code(),
            stdout: String::from_utf8(output.stdout).unwrap(),
            stderr: String::from_utf8(output.stderr).unwrap(),
        }
    }
}

/// The script's exit code, standard output and standard error.
#[derive(Debug)]
struct Run {
    code: Option<i32>,
    stdout: String,
    stderr: String,
}

/// The lines of the log that set the secret or rerun a job.
fn writes(log: &str) -> Vec<&str> {
    log.lines()
        .filter(|line| line.starts_with("secret ") || line.starts_with("run rerun "))
        .collect()
}

const SET: &str = "secret set RELEASE_APP_PRIVATE_KEY --org crumbkit --visibility selected --repos crumbkit,starmap";
const RERUN_CRUMBKIT: &str = "run rerun 101 -R crumbkit/crumbkit --job 9001";
const RERUN_STARMAP: &str = "run rerun 101 -R crumbkit/starmap --job 9001";

#[test]
fn a_rotation_sets_the_key_through_standard_input_and_never_prints_it() {
    let stage = Stage::new();
    let run = stage.run(&["key.pem"], "deleted\n");

    assert_eq!(run.code, Some(0), "{run:?}");
    let sent = fs::read_to_string(stage.path("secret-stdin")).unwrap();
    assert!(sent.contains(CANARY), "the key went to gh's standard input");
    assert!(
        !stage.log().contains(CANARY),
        "the key is on no command line"
    );
    assert!(!run.stdout.contains(CANARY) && !run.stderr.contains(CANARY));
}

#[test]
fn a_rotation_sets_the_secret_for_crumbkit_and_starmap_only_and_reruns_both_jobs_twice() {
    let stage = Stage::new();
    let run = stage.run(&["key.pem"], "deleted\n");

    assert_eq!(run.code, Some(0), "{run:?}");
    assert_eq!(
        writes(&stage.log()),
        [
            SET,
            RERUN_CRUMBKIT,
            RERUN_STARMAP,
            RERUN_CRUMBKIT,
            RERUN_STARMAP
        ]
    );
}

#[test]
fn the_old_key_is_asked_for_only_after_both_jobs_succeeded_with_the_new_one() {
    let stage = Stage::new();
    let run = stage.run(&["key.pem"], "deleted\n");

    let starmap = run
        .stdout
        .find("pull-request job of crumbkit/starmap succeeded")
        .unwrap();
    let ask = run.stdout.find("Delete every other key").unwrap();
    assert!(starmap < ask, "{}", run.stdout);
    // A failed earlier rotation can leave a second key made today.
    assert!(
        run.stdout.contains("keeping only the newest one"),
        "{}",
        run.stdout
    );
}

#[test]
fn a_release_job_that_fails_with_the_new_key_stops_before_the_old_key_is_asked_for() {
    let stage = Stage::new();
    stage.write("crumbkit_starmap/jobs-2.json", &jobs("failure", "failure"));
    let run = stage.run(&["key.pem"], "deleted\n");

    assert_eq!(run.code, Some(1), "{run:?}");
    assert!(
        !run.stdout.contains("Delete every other key"),
        "{}",
        run.stdout
    );
    assert!(
        run.stderr.contains("now holds the new key")
            && run.stderr.contains("fail until it holds a key that works")
            && run.stderr.contains("scripts/rotate-release-key <"),
        "{}",
        run.stderr
    );
    assert!(!run.stderr.contains("still works"), "{}", run.stderr);
    assert!(!run.stderr.contains("old key file"), "{}", run.stderr);
    assert_eq!(writes(&stage.log()), [SET, RERUN_CRUMBKIT, RERUN_STARMAP]);
}

#[test]
fn a_job_whose_token_step_did_not_succeed_counts_as_failed() {
    let stage = Stage::new();
    stage.write("crumbkit_crumbkit/jobs-2.json", &jobs("success", "skipped"));
    let run = stage.run(&["key.pem"], "deleted\n");

    assert_eq!(run.code, Some(1), "{run:?}");
    assert!(!run.stdout.contains("Delete every other key"));
}

#[test]
fn a_rerun_that_github_has_not_started_is_not_read_as_its_old_attempt() {
    let stage = Stage::new();
    // Attempt 1 succeeded and attempt 2 fails. The first read after the
    // rerun still shows attempt 1.
    stage.write("crumbkit_crumbkit/jobs-1.json", &jobs("success", "success"));
    stage.write("crumbkit_crumbkit/jobs-2.json", &jobs("failure", "failure"));
    stage.write("crumbkit_crumbkit/lag", "1");
    let run = stage.run(&["key.pem"], "deleted\n");

    assert_eq!(run.code, Some(1), "{run:?}");
    assert!(stage.log().contains("--attempt 2 --json jobs"));
}

#[test]
fn a_rerun_that_does_not_finish_within_the_limit_exits_1_after_reading_it_until_the_limit() {
    let stage = Stage::new();
    stage.write("crumbkit_crumbkit/status", "in_progress");
    let run = stage.run_with(
        &["key.pem"],
        "deleted\n",
        &[
            ("ROTATE_POLL_SECONDS", "1"),
            ("ROTATE_TIMEOUT_SECONDS", "2"),
        ],
    );

    assert_eq!(run.code, Some(1), "{run:?}");
    assert!(
        run.stderr.contains("did not finish within 2 seconds"),
        "{}",
        run.stderr
    );
    // Reads after 0, 1 and 2 seconds of waiting.
    let reads = stage
        .log()
        .lines()
        .filter(|line| line.contains("crumbkit/crumbkit --json attempt,status"))
        .count();
    assert_eq!(reads, 3, "{}", stage.log());
    assert!(
        run.stderr.contains("now holds the new key")
            && run.stderr.contains("scripts/rotate-release-key --check"),
        "{}",
        run.stderr
    );
    assert!(!run.stderr.contains("still works"), "{}", run.stderr);
    assert!(!run.stdout.contains("Delete every other key"));
}

#[test]
fn a_newest_release_run_of_an_older_commit_stops_before_the_key_is_set() {
    let stage = Stage::new();
    stage.write("crumbkit_starmap/commit.json", r#"{"sha": "bbbb2222"}"#);
    let run = stage.run(&["key.pem"], "deleted\n");

    assert_eq!(run.code, Some(2), "{run:?}");
    assert!(
        run.stderr.contains("not of main's newest commit"),
        "{}",
        run.stderr
    );
    assert_eq!(writes(&stage.log()), Vec::<&str>::new());
}

#[test]
fn a_newest_release_run_that_has_not_finished_stops_before_the_key_is_set() {
    let stage = Stage::new();
    stage.write("crumbkit_crumbkit/runs.json", &runs("in_progress", 1));
    let run = stage.run(&["key.pem"], "deleted\n");

    assert_eq!(run.code, Some(2), "{run:?}");
    assert_eq!(writes(&stage.log()), Vec::<&str>::new());
}

#[test]
fn a_refused_secret_set_stops_before_any_rerun() {
    let stage = Stage::new();
    stage.write("secret-code", "1");
    let run = stage.run(&["key.pem"], "deleted\n");

    assert_eq!(run.code, Some(2), "{run:?}");
    assert_eq!(writes(&stage.log()), [SET]);
}

#[test]
fn without_the_answer_deleted_the_script_exits_1_and_reruns_nothing_more() {
    let stage = Stage::new();
    let run = stage.run(&["key.pem"], "");

    assert_eq!(run.code, Some(1), "{run:?}");
    assert!(run.stderr.contains("still works"), "{}", run.stderr);
    assert_eq!(writes(&stage.log()), [SET, RERUN_CRUMBKIT, RERUN_STARMAP]);
}

#[test]
fn a_file_that_is_not_a_pem_private_key_is_refused_before_any_call() {
    let stage = Stage::new();
    stage.write("not-a-key.txt", "ghp_not_a_key\n");
    let run = stage.run(&["not-a-key.txt"], "deleted\n");

    assert_eq!(run.code, Some(2), "{run:?}");
    assert_eq!(stage.log(), "");
}

#[test]
fn a_dry_run_sets_nothing_and_reruns_nothing_and_names_what_it_would_run() {
    let stage = Stage::new();
    let run = stage.run(&["--dry-run", "key.pem"], "");

    assert_eq!(run.code, Some(0), "{run:?}");
    assert_eq!(writes(&stage.log()), Vec::<&str>::new());
    assert!(
        run.stdout
            .contains(&format!("would run: gh {SET} < key.pem")),
        "{}",
        run.stdout
    );
    assert!(
        run.stdout
            .contains(&format!("would run: gh {RERUN_CRUMBKIT}"))
    );
    assert!(
        run.stdout
            .contains(&format!("would run: gh {RERUN_STARMAP}"))
    );
}

#[test]
fn check_reruns_both_jobs_once_and_sets_no_secret() {
    let stage = Stage::new();
    let run = stage.run(&["--check"], "");

    assert_eq!(run.code, Some(0), "{run:?}");
    assert_eq!(writes(&stage.log()), [RERUN_CRUMBKIT, RERUN_STARMAP]);
}

#[test]
fn a_job_that_fails_after_the_old_key_is_deleted_says_releases_are_failing_and_names_a_new_key() {
    let stage = Stage::new();
    // Attempt 2 is the first confirmation and attempt 3 the one after
    // `deleted`.
    stage.write("crumbkit_crumbkit/jobs-3.json", &jobs("failure", "failure"));
    let run = stage.run(&["key.pem"], "deleted\n");

    assert_eq!(run.code, Some(1), "{run:?}");
    assert!(
        run.stderr.contains("release pull requests are failing now")
            && run.stderr.contains("scripts/rotate-release-key <"),
        "{}",
        run.stderr
    );
    assert!(!run.stderr.contains("still works"), "{}", run.stderr);
    assert!(!run.stderr.contains("start again"), "{}", run.stderr);
}

#[test]
fn check_with_a_failing_job_says_releases_are_failing_and_names_a_new_key() {
    let stage = Stage::new();
    stage.write("crumbkit_starmap/jobs-2.json", &jobs("failure", "failure"));
    let run = stage.run(&["--check"], "");

    assert_eq!(run.code, Some(1), "{run:?}");
    assert!(
        run.stderr.contains("release pull requests are failing now")
            && run.stderr.contains("scripts/rotate-release-key <"),
        "{}",
        run.stderr
    );
    assert!(!run.stderr.contains("still works"), "{}", run.stderr);
    assert!(!run.stderr.contains("start again"), "{}", run.stderr);
}

#[test]
fn check_with_a_newest_run_of_an_older_commit_names_check_as_the_next_step() {
    let stage = Stage::new();
    stage.write("crumbkit_starmap/commit.json", r#"{"sha": "bbbb2222"}"#);
    let run = stage.run(&["--check"], "");

    assert_eq!(run.code, Some(2), "{run:?}");
    assert!(
        run.stderr.contains("scripts/rotate-release-key --check"),
        "{}",
        run.stderr
    );
    assert!(!run.stderr.contains("start again"), "{}", run.stderr);
    assert!(!run.stderr.contains("still works"), "{}", run.stderr);
}

#[test]
fn a_repository_secret_of_the_same_name_stops_before_the_key_is_set() {
    let stage = Stage::new();
    stage.write(
        "crumbkit_crumbkit/actions_secrets.json",
        r#"{"total_count": 1, "secrets": [{"name": "RELEASE_APP_PRIVATE_KEY"}]}"#,
    );
    let run = stage.run(&["key.pem"], "deleted\n");

    assert_eq!(run.code, Some(2), "{run:?}");
    assert!(
        run.stderr
            .contains("crumbkit/crumbkit has a repository secret"),
        "{}",
        run.stderr
    );
    assert_eq!(writes(&stage.log()), Vec::<&str>::new());
}

#[test]
fn an_environment_secret_of_the_same_name_stops_before_the_key_is_set() {
    let stage = Stage::new();
    stage.write(
        "crumbkit_starmap/environments.json",
        r#"{"total_count": 1, "environments": [{"name": "release"}]}"#,
    );
    stage.write(
        "crumbkit_starmap/environments_release_secrets.json",
        r#"{"total_count": 1, "secrets": [{"name": "RELEASE_APP_PRIVATE_KEY"}]}"#,
    );
    let run = stage.run(&["key.pem"], "deleted\n");

    assert_eq!(run.code, Some(2), "{run:?}");
    assert!(
        run.stderr
            .contains("environment release of crumbkit/starmap"),
        "{}",
        run.stderr
    );
    assert_eq!(writes(&stage.log()), Vec::<&str>::new());
}

#[test]
fn an_environment_with_other_secrets_does_not_stop_the_rotation() {
    let stage = Stage::new();
    stage.write(
        "crumbkit_starmap/environments.json",
        r#"{"total_count": 1, "environments": [{"name": "release"}]}"#,
    );
    stage.write(
        "crumbkit_starmap/environments_release_secrets.json",
        r#"{"total_count": 1, "secrets": [{"name": "OTHER"}]}"#,
    );
    let run = stage.run(&["key.pem"], "deleted\n");

    assert_eq!(run.code, Some(0), "{run:?}");
    assert!(
        stage
            .log()
            .contains("api repos/crumbkit/starmap/environments/release/secrets"),
        "{}",
        stage.log()
    );
}

#[test]
fn a_file_that_is_not_exactly_one_pem_private_key_is_refused_before_any_call() {
    let rsa = "RSA PRIVATE KEY";
    let shapes = [
        (
            "mismatched kinds",
            marker("BEGIN", rsa) + "\nQUJD\n" + &marker("END", "PRIVATE KEY") + "\n",
        ),
        ("no body", pem(rsa, &[])),
        ("two keys", pem(rsa, &["QUJD"]) + &pem(rsa, &["QUJD"])),
        (
            "a certificate inside",
            pem(
                rsa,
                &[
                    "QUJD",
                    &marker("BEGIN", "CERTIFICATE"),
                    "QUJD",
                    &marker("END", "CERTIFICATE"),
                ],
            ),
        ),
        ("a body that is not base64", pem(rsa, &["ghp_not-a-key"])),
        (
            "a header line",
            pem(rsa, &["Proc-Type: 4,ENCRYPTED", "QUJD"]),
        ),
    ];
    for (shape, text) in shapes {
        let stage = Stage::new();
        stage.write("bad.pem", &text);
        let run = stage.run(&["bad.pem"], "deleted\n");

        assert_eq!(run.code, Some(2), "{shape}: {run:?}");
        assert_eq!(stage.log(), "", "{shape}");
    }
}

#[test]
fn a_pkcs8_private_key_is_accepted() {
    let stage = Stage::new();
    stage.write("pkcs8.pem", &pem("PRIVATE KEY", &["QUJD", "REVG"]));
    let run = stage.run(&["--dry-run", "pkcs8.pem"], "");

    assert_eq!(run.code, Some(0), "{run:?}");
}

#[test]
fn a_poll_interval_of_0_or_with_a_leading_zero_is_refused_before_any_call() {
    for poll in ["0", "08"] {
        let stage = Stage::new();
        let run = stage.run_with(&["key.pem"], "deleted\n", &[("ROTATE_POLL_SECONDS", poll)]);

        assert_eq!(run.code, Some(2), "{poll}: {run:?}");
        assert_eq!(stage.log(), "", "{poll}");
    }
}

#[test]
fn gh_error_text_is_never_printed_and_its_http_status_is() {
    for call in [
        "commits/main",
        "run list",
        "actions/secrets",
        "secret set",
        "run rerun",
    ] {
        let stage = Stage::new();
        stage.write("error-on", call);
        let run = stage.run(&["key.pem"], "deleted\n");

        assert_eq!(run.code, Some(2), "{call}: {run:?}");
        assert!(stage.log().contains(call), "{call}: {}", stage.log());
        assert!(
            !run.stdout.contains(GH_CANARY) && !run.stderr.contains(GH_CANARY),
            "{call}: {run:?}"
        );
        assert!(run.stderr.contains("HTTP 403"), "{call}: {}", run.stderr);
    }
}

#[test]
fn a_finished_rotation_names_the_key_file_to_delete_and_keeps_it() {
    let stage = Stage::new();
    let run = stage.run(&["key.pem"], "deleted\n");

    assert_eq!(run.code, Some(0), "{run:?}");
    assert!(
        run.stdout.contains("Delete the key file key.pem"),
        "{}",
        run.stdout
    );
    assert!(stage.path("key.pem").exists(), "the script deletes no file");
}

#[test]
fn a_release_run_too_old_to_rerun_stops_before_the_key_is_set() {
    let stage = Stage::new();
    stage.write(
        "crumbkit_starmap/runs.json",
        &runs("completed", 29 * 24 + 1),
    );
    let run = stage.run(&["key.pem"], "deleted\n");

    assert_eq!(run.code, Some(2), "{run:?}");
    assert!(
        run.stderr.contains("days old") && run.stderr.contains("push a commit to main"),
        "{}",
        run.stderr
    );
    assert_eq!(writes(&stage.log()), Vec::<&str>::new());
}

#[test]
fn a_release_run_28_days_old_is_rerun() {
    let stage = Stage::new();
    stage.write("crumbkit_starmap/runs.json", &runs("completed", 28 * 24));
    let run = stage.run(&["key.pem"], "deleted\n");

    assert_eq!(run.code, Some(0), "{run:?}");
}

#[test]
fn a_dry_run_of_either_form_prints_no_key_text() {
    for args in [&["--dry-run", "key.pem"][..], &["--dry-run", "--check"][..]] {
        let stage = Stage::new();
        let run = stage.run(args, "");

        assert_eq!(run.code, Some(0), "{args:?}: {run:?}");
        assert!(
            !run.stdout.contains(CANARY) && !run.stderr.contains(CANARY),
            "{args:?}: {run:?}"
        );
        assert!(!stage.log().contains(CANARY), "{args:?}");
    }
}

#[test]
fn a_dry_run_with_a_key_file_stops_when_a_repository_copy_exists() {
    let stage = Stage::new();
    stage.write(
        "crumbkit_crumbkit/actions_secrets.json",
        r#"{"total_count": 1, "secrets": [{"name": "RELEASE_APP_PRIVATE_KEY"}]}"#,
    );
    let run = stage.run(&["--dry-run", "key.pem"], "");

    assert_eq!(run.code, Some(2), "{run:?}");
    assert!(
        run.stderr
            .contains("crumbkit/crumbkit has a repository secret"),
        "{}",
        run.stderr
    );
    assert!(!run.stdout.contains("would run"), "{}", run.stdout);
}

#[test]
fn check_with_copies_passes_and_warns_that_it_tested_each_copy() {
    let stage = Stage::new();
    stage.write(
        "crumbkit_crumbkit/actions_secrets.json",
        r#"{"total_count": 1, "secrets": [{"name": "RELEASE_APP_PRIVATE_KEY"}]}"#,
    );
    stage.write(
        "crumbkit_starmap/environments.json",
        r#"{"total_count": 1, "environments": [{"name": "release"}]}"#,
    );
    stage.write(
        "crumbkit_starmap/environments_release_secrets.json",
        r#"{"total_count": 1, "secrets": [{"name": "RELEASE_APP_PRIVATE_KEY"}]}"#,
    );
    let run = stage.run(&["--check"], "");

    assert_eq!(run.code, Some(0), "{run:?}");
    assert_eq!(writes(&stage.log()), [RERUN_CRUMBKIT, RERUN_STARMAP]);
    for copy in [
        "the repository secret of crumbkit/crumbkit",
        "the secret of environment release of crumbkit/starmap",
    ] {
        assert!(run.stdout.contains(copy), "{copy}: {}", run.stdout);
    }
    assert!(
        run.stdout.contains("in place of the organisation secret"),
        "{}",
        run.stdout
    );
    assert!(
        !run.stdout
            .contains("Both release jobs succeeded with the stored key."),
        "{}",
        run.stdout
    );
}

#[test]
fn a_dry_run_check_with_a_copy_warns_and_makes_only_read_calls() {
    let stage = Stage::new();
    stage.write(
        "crumbkit_crumbkit/actions_secrets.json",
        r#"{"total_count": 1, "secrets": [{"name": "RELEASE_APP_PRIVATE_KEY"}]}"#,
    );
    let run = stage.run(&["--dry-run", "--check"], "");

    assert_eq!(run.code, Some(0), "{run:?}");
    assert_eq!(writes(&stage.log()), Vec::<&str>::new());
    assert!(
        run.stdout
            .contains("the repository secret of crumbkit/crumbkit"),
        "{}",
        run.stdout
    );
}
