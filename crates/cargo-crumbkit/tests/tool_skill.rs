//! End-to-end tests of `tool-skill check`, which build shelf and check a skill
//! file and a skill folder whose command lines fail against shelf's commands,
//! build cargo crumbkit and check its own skill, and check skills against an
//! installed shelf found on `PATH`.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;

/// The target directory of the cargo builds of `tool-skill check` in these
/// tests, which weigh's and docs' end-to-end tests share. `tool-skill check`
/// builds shelf with shelf's own features, so a build in the shared target
/// directory would replace the shelf binary that other tests run.
const TARGET_DIR: &str = concat!(env!("CARGO_TARGET_TMPDIR"), "/weigh");

/// A skill file with one passing command line in prose, three failing ones
/// in a fenced block and one more passing one in prose.
const FAILING: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/shelf-skill-failing.md"
);

/// A skill folder whose `SKILL.md` passes, whose `REVIEW.md` and
/// `lending/SKILL.md` each hold a failing command line, and whose `notes.txt`
/// holds one that the check never reads.
const FOLDER: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/shelf-skill-folder"
);

/// Runs `cargo crumbkit tool-skill check --bin shelf --skill <FAILING>` with
/// `args` after it.
fn check(args: &[&str]) -> std::io::Result<Output> {
    check_path(FAILING, args)
}

/// Runs `cargo crumbkit tool-skill check --bin shelf --skill <skill>` with
/// `args` after it.
fn check_path(skill: &str, args: &[&str]) -> std::io::Result<Output> {
    #[expect(
        clippy::disallowed_methods,
        reason = "the test runs the built binary as cargo runs a subcommand; the run ends by itself and still has no deadline of its own (KIT-PROC-1)"
    )]
    Command::new(env!("CARGO_BIN_EXE_cargo-crumbkit"))
        .args([
            "crumbkit",
            "tool-skill",
            "check",
            "--bin",
            "shelf",
            "--skill",
            skill,
        ])
        .args(args)
        .env("CARGO_TERM_QUIET", "true")
        .env("CARGO_TARGET_DIR", TARGET_DIR)
        .output()
}

#[test]
fn a_skill_with_failing_command_lines_prints_each_failure_and_exits_1() {
    let output = check(&[]).unwrap();
    let stdout = String::from_utf8(output.stdout).unwrap();

    assert_eq!(output.status.code(), Some(1), "{stdout}");
    assert_eq!(
        stdout,
        format!(
            "Checked 5 shelf command lines in {FAILING}, and 3 failed.\n\
             {FAILING}:6: shelf books lsit: `lsit` is not a command of `shelf books`\n\
             {FAILING}:7: shelf books list --limit: `--limit` needs a value\n\
             {FAILING}:8: shelf books list --author Austen: `shelf books list` has no flag `--author`\n"
        )
    );
}

#[test]
fn json_holds_every_command_line_with_the_failing_ones_first() {
    let output = check(&["--json"]).unwrap();
    let document: Value = serde_json::from_slice(&output.stdout).unwrap();

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(document["schema"], "crumbkit/tool-skill-check/v1");
    let rows: Vec<(u64, Option<&str>)> = document["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| (row["line"].as_u64().unwrap(), row["reason"].as_str()))
        .collect();
    assert_eq!(
        rows,
        [
            (6, Some("`lsit` is not a command of `shelf books`")),
            (7, Some("`--limit` needs a value")),
            (8, Some("`shelf books list` has no flag `--author`")),
            (3, None),
            (11, None),
        ]
    );
    assert_eq!(document["summary"]["failed"], 3);
}

#[test]
fn a_skill_folder_prints_the_failures_of_every_markdown_file_in_it_and_exits_1() {
    let output = check_path(FOLDER, &[]).unwrap();
    let stdout = String::from_utf8(output.stdout).unwrap();
    let review = Path::new(FOLDER).join("REVIEW.md");
    let lending = Path::new(FOLDER).join("lending").join("SKILL.md");

    assert_eq!(output.status.code(), Some(1), "{stdout}");
    assert_eq!(
        stdout,
        format!(
            "Checked 4 shelf command lines in {FOLDER}, and 2 failed.\n\
             {}:5: shelf books list --author Austen: `shelf books list` has no flag `--author`\n\
             {}:6: shelf books sumarize: `sumarize` is not a command of `shelf books`\n",
            review.display(),
            lending.display()
        )
    );
}

#[test]
fn every_command_line_of_cargo_crumbkit_s_own_skill_passes_tool_skill_check() {
    #[expect(
        clippy::disallowed_methods,
        reason = "the test runs the built binary as cargo runs a subcommand; the run ends by itself and still has no deadline of its own (KIT-PROC-1)"
    )]
    let output = Command::new(env!("CARGO_BIN_EXE_cargo-crumbkit"))
        .args(["crumbkit", "tool-skill", "check", "--bin", "cargo-crumbkit"])
        .args(["--long"])
        .env("CARGO_TERM_QUIET", "true")
        .env("CARGO_TARGET_DIR", TARGET_DIR)
        .output()
        .unwrap();
    let stdout = String::from_utf8(output.stdout).unwrap();

    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(
        stdout.contains("cargo crumbkit tool-skill check --bin <NAME>"),
        "{stdout}"
    );
}

/// Writes `text` to the file at `path`, for a fixture that the test owns.
/// Only the Unix tests write fixtures.
#[cfg(unix)]
fn write(path: impl AsRef<Path>, text: impl AsRef<[u8]>) -> std::io::Result<()> {
    #[expect(
        clippy::disallowed_methods,
        reason = "the test writes fixtures into its own temporary folder"
    )]
    std::fs::write(path, text)
}

/// Creates the folder at `path` and its parents, for a fixture that the
/// test owns. Only the Unix tests make fixture folders.
#[cfg(unix)]
fn make_dir(path: impl AsRef<Path>) -> std::io::Result<()> {
    #[expect(
        clippy::disallowed_methods,
        reason = "the test creates fixtures in its own temporary folder"
    )]
    std::fs::create_dir_all(path)
}

/// Builds shelf as `--bin shelf` does and returns the folder that holds
/// the built binary, which the tests of `--installed` put on `PATH`.
fn built_shelf_folder() -> std::io::Result<PathBuf> {
    let output = check(&[])?;
    assert_eq!(output.status.code(), Some(1), "the build of shelf failed");
    let folder = Path::new(TARGET_DIR).join("debug");
    let binary = folder.join(format!("shelf{}", std::env::consts::EXE_SUFFIX));
    assert!(binary.is_file(), "{} was not built", binary.display());
    Ok(folder)
}

/// Runs `cargo crumbkit tool-skill check` with `args`, `path` as its `PATH`
/// and `folder` as its current folder. `CARGO` names no program, so a run
/// that tried to build a tool would fail.
fn installed(args: &[&str], path: &OsStr, folder: &Path) -> std::io::Result<Output> {
    #[expect(
        clippy::disallowed_methods,
        reason = "the test runs the built binary as cargo runs a subcommand; the run ends by itself and still has no deadline of its own (KIT-PROC-1)"
    )]
    Command::new(env!("CARGO_BIN_EXE_cargo-crumbkit"))
        .args(["crumbkit", "tool-skill", "check"])
        .args(args)
        .env("PATH", path)
        .env("CARGO", "/nonexistent/cargo")
        .current_dir(folder)
        .output()
}

#[test]
fn an_installed_tool_is_checked_without_a_build() {
    let path = built_shelf_folder().unwrap().into_os_string();

    let output = installed(
        &["--installed", "shelf", "--skill", FAILING],
        &path,
        Path::new(env!("CARGO_MANIFEST_DIR")),
    )
    .unwrap();
    let stdout = String::from_utf8(output.stdout).unwrap();

    assert_eq!(output.status.code(), Some(1), "{stdout}");
    assert_eq!(
        stdout,
        format!(
            "Checked 5 shelf command lines in {FAILING}, and 3 failed.\n\
             {FAILING}:6: shelf books lsit: `lsit` is not a command of `shelf books`\n\
             {FAILING}:7: shelf books list --limit: `--limit` needs a value\n\
             {FAILING}:8: shelf books list --author Austen: `shelf books list` has no flag `--author`\n"
        )
    );
}

/// The skill file of the proof case, whose fenced line names `command`
/// after a global option with a placeholder value.
#[cfg(unix)]
fn proof_skill(command: &str) -> String {
    format!(
        "# Pull requests\n\nOpen one as below.\n\n```sh\nshelf --fields <FIELD> books {command}\n```\n"
    )
}

#[cfg(unix)]
#[test]
fn a_removed_command_put_back_into_a_linked_skill_folder_fails_naming_its_file_and_line() {
    let path = built_shelf_folder().unwrap().into_os_string();
    let temp = tempfile::tempdir().unwrap();
    let real = temp.path().join("real");
    make_dir(real.join("pr")).unwrap();
    make_dir(real.join(".trash/pr")).unwrap();
    write(real.join(".trash/pr/SKILL.md"), proof_skill("gone")).unwrap();
    let skills = temp.path().join("skills");
    make_dir(&skills).unwrap();
    std::os::unix::fs::symlink(real.join("pr"), skills.join("pr")).unwrap();
    let skill = skills.join("pr").join("SKILL.md");
    let skills_arg = skills.to_str().unwrap();

    write(real.join("pr/SKILL.md"), proof_skill("gone")).unwrap();
    let failed = installed(
        &["--installed", "shelf", "--skill", skills_arg],
        &path,
        temp.path(),
    )
    .unwrap();
    write(real.join("pr/SKILL.md"), proof_skill("list")).unwrap();
    let repaired = installed(
        &["--installed", "shelf", "--skill", skills_arg],
        &path,
        temp.path(),
    )
    .unwrap();

    let stdout = String::from_utf8(failed.stdout).unwrap();
    assert_eq!(failed.status.code(), Some(1), "{stdout}");
    assert_eq!(
        stdout,
        format!(
            "Checked 1 shelf command lines in {skills_arg}, and 1 failed.\n\
             {}:6: shelf --fields <FIELD> books gone: `gone` is not a command of `shelf books`\n",
            skill.display()
        )
    );
    let stdout = String::from_utf8(repaired.stdout).unwrap();
    assert_eq!(repaired.status.code(), Some(0), "{stdout}");
    assert_eq!(
        stdout,
        format!("Checked 1 shelf command lines in {skills_arg}, and 0 failed.\n")
    );
}

#[test]
fn a_name_that_is_not_on_path_is_refused_naming_it() {
    let temp = tempfile::tempdir().unwrap();

    let output = installed(
        &[
            "--installed",
            "no-such-tool-of-crumbkit",
            "--skill",
            FAILING,
        ],
        temp.path().as_os_str(),
        temp.path(),
    )
    .unwrap();

    let stderr = String::from_utf8(output.stderr).unwrap();
    assert_ne!(output.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&output.stdout), "");
    assert!(
        stderr.contains("no program called `no-such-tool-of-crumbkit` is on PATH"),
        "{stderr}"
    );
}

#[test]
fn installed_needs_a_skill_path_and_refuses_bin() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().as_os_str();

    for args in [
        &["--installed", "shelf"][..],
        &["--installed", "shelf", "--bin", "shelf", "--skill", FAILING][..],
        &[][..],
    ] {
        let output = installed(args, path, temp.path()).unwrap();
        assert_eq!(output.status.code(), Some(2), "{args:?}");
    }
}

/// A `fake/commands-list/v1` document of one command, which the fake
/// installed tool prints.
#[cfg(unix)]
const FAKE_DOCUMENT: &str = r#"{"schema":"fake/commands-list/v1","data":[{"path":"fake","about":null,"long_about":null,"arguments":[],"examples":[],"columns":[],"form":null,"exits":[],"effects":null}],"total":1}"#;

/// The variables that `/bin/sh` sets for itself, which the fake tool's
/// `env` sees although cargo crumbkit never passed them.
#[cfg(unix)]
const SHELL_SET: [&str; 4] = ["PWD", "SHLVL", "OLDPWD", "_"];

#[cfg(unix)]
#[test]
fn an_installed_tool_runs_once_in_the_current_folder_with_a_cleared_environment_and_temporary_xdg_folders()
 {
    use std::os::unix::fs::PermissionsExt as _;

    let temp = tempfile::tempdir().unwrap();
    let bin = temp.path().join("bin");
    let work = temp.path().join("work");
    let scratch = temp.path().join("tmp");
    let record = temp.path().join("record");
    for folder in [&bin, &work, &scratch, &record] {
        make_dir(folder).unwrap();
    }
    write(work.join("SKILL.md"), "Run `fake`.\n").unwrap();
    let record_path = record.display();
    let script = format!(
        "#!/bin/sh\n\
         printf '%s\\n' \"$@\" >> {record_path}/args\n\
         /usr/bin/env > {record_path}/env\n\
         /bin/pwd -P > {record_path}/pwd\n\
         printf '%s' '{FAKE_DOCUMENT}'\n"
    );
    let fake = bin.join("fake");
    write(&fake, script).unwrap();
    std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();

    #[expect(
        clippy::disallowed_methods,
        reason = "the test runs the built binary as cargo runs a subcommand; the run ends by itself and still has no deadline of its own (KIT-PROC-1)"
    )]
    let output = Command::new(env!("CARGO_BIN_EXE_cargo-crumbkit"))
        .args(["crumbkit", "tool-skill", "check", "--installed", "fake"])
        .args(["--skill", "SKILL.md"])
        .env("PATH", &bin)
        .env("TMPDIR", &scratch)
        .env("CRUMBKIT_TEST_SECRET", "kept-out")
        .env("CARGO", "/nonexistent/cargo")
        .current_dir(&work)
        .output()
        .unwrap();

    let stdout = String::from_utf8(output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert_eq!(
        std::fs::read_to_string(record.join("args")).unwrap(),
        "commands\nlist\n--all\n--json\n--full\n"
    );
    assert_eq!(
        std::fs::read_to_string(record.join("pwd"))
            .unwrap()
            .trim_end(),
        work.canonicalize().unwrap().to_str().unwrap()
    );
    let env = std::fs::read_to_string(record.join("env")).unwrap();
    let scratch_real = scratch.canonicalize().unwrap();
    let mut names = Vec::new();
    for line in env.lines() {
        let (name, value) = line.split_once('=').unwrap();
        if SHELL_SET.contains(&name) {
            continue;
        }
        let value = Path::new(value);
        assert!(
            value.starts_with(&scratch_real) || value.starts_with(&scratch),
            "{line}"
        );
        // The temporary folders are gone once the check ends.
        assert!(!value.exists(), "{line}");
        names.push(name);
    }
    names.sort_unstable();
    assert_eq!(
        names,
        [
            "XDG_CACHE_HOME",
            "XDG_CONFIG_HOME",
            "XDG_DATA_HOME",
            "XDG_STATE_HOME"
        ]
    );
}
