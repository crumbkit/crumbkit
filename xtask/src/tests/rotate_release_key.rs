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
const CANARY: &str = "CANARY-KEY-BODY-4f2b9c";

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

/// A temporary folder with the stand-in, its answers and a key file. Each
/// repository's newest release run is run 101, finished, of main's newest
/// commit, and every attempt of its pull-request job succeeds.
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
            stage.write(
                &format!("{repo}/runs.json"),
                r#"[{"databaseId": 101, "headSha": "aaaa1111", "status": "completed", "attempt": 1}]"#,
            );
            stage.write(&format!("{repo}/jobs.json"), &jobs("success", "success"));
            stage.write(&format!("{repo}/attempt"), "1");
        }
        stage.write(
            "key.pem",
            &format!("-----BEGIN RSA PRIVATE KEY-----\n{CANARY}\n-----END RSA PRIVATE KEY-----\n"),
        );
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
            .env("ROTATE_POLL_SECONDS", "0")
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
            stdin.write_all(input.as_bytes()).unwrap();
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
        run.stderr.contains("the old key still works"),
        "{}",
        run.stderr
    );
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
fn a_rerun_that_does_not_finish_in_time_exits_1_and_keeps_the_old_key() {
    let stage = Stage::new();
    stage.write("crumbkit_crumbkit/status", "in_progress");
    let run = stage.run_with(
        &["key.pem"],
        "deleted\n",
        &[("ROTATE_TIMEOUT_SECONDS", "0")],
    );

    assert_eq!(run.code, Some(1), "{run:?}");
    assert!(
        run.stderr.contains("did not finish within 0 seconds"),
        "{}",
        run.stderr
    );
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
    stage.write(
        "crumbkit_crumbkit/runs.json",
        r#"[{"databaseId": 101, "headSha": "aaaa1111", "status": "in_progress", "attempt": 1}]"#,
    );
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
