//! Tests for running the tool's binary.
//!
//! Most tests run programs that Linux and macOS both have: `/bin/sh`,
//! `/bin/echo` and `/usr/bin/env`. Windows lacks them, so those tests run
//! only on Unix.

use std::path::Path;

use crumbkit::Spelling;

#[cfg(unix)]
use super::find;
use crumbkit_markdown::commands::CommandPath;

use super::{Listed, Tool, Used, listed, quoted_line, used};

/// A `shelf/commands-list/v1` document of two commands, with fields that
/// `weigh` does not read.
const DOCUMENT: &str = r#"{"schema":"shelf/commands-list/v1","data":[
{"path":"shelf","about":"Browse","long_about":null,"arguments":[],"examples":[],"columns":[],"form":null,"exits":[],"effects":null},
{"path":"shelf books list","about":"List","long_about":null,"arguments":[],"examples":[
{"command":"shelf books list","about":"Print the first page"},
{"command":"shelf books list --author 'Jane Austen'","about":"Print one author's books"}],"columns":[],"form":null,"exits":[],"effects":null}
],"total":2}"#;

/// Returns the path of `line`.
fn path(line: &str) -> CommandPath {
    CommandPath::parse(line).unwrap()
}

/// Returns the spelled code of `error`.
fn code(error: &impl crumbkit::Failure) -> String {
    Spelling::COLONS.spell(error.code())
}

#[test]
fn a_commands_document_gives_each_command_s_path_and_example_command_lines() {
    assert_eq!(
        listed(DOCUMENT.as_bytes()).unwrap(),
        vec![
            Listed {
                path: path("shelf"),
                examples: vec![],
            },
            Listed {
                path: path("shelf books list"),
                examples: vec![
                    "shelf books list".to_owned(),
                    "shelf books list --author 'Jane Austen'".to_owned(),
                ],
            },
        ]
    );
}

#[test]
fn output_that_is_not_a_commands_document_gives_the_reason() {
    let other = DOCUMENT.replace("shelf/commands-list/v1", "shelf/books-list/v1");

    assert_eq!(
        listed(other.as_bytes()).unwrap_err().to_string(),
        "the input is a shelf/books-list/v1 document, which is not the commands-list/v1 document of the tool that its root command names"
    );
    assert_eq!(
        listed(b"PATH  ABOUT\nshelf  Browse\n")
            .unwrap_err()
            .to_string(),
        "the input is not the document that `commands list --all --json --full` prints"
    );
}

#[test]
fn listed_commands_refuse_a_document_with_another_tool_s_component() {
    let other = DOCUMENT.replace("shelf/commands-list/v1", "till/commands-list/v1");

    assert_eq!(
        listed(other.as_bytes()).unwrap_err().to_string(),
        "the input is a till/commands-list/v1 document, which is not the commands-list/v1 document of the tool that its root command names"
    );
}

/// A `crumbkit/self-figures-list/v1` document of two commands, with fields
/// that `weigh` does not read.
const FIGURES: &str = r#"{"schema":"crumbkit/self-figures-list/v1","data":[
{"command":"shelf","runs":0,"help_pages":1,"help_before":0,"refused":0,"failed":0,"p95_ms":null,"p95_out_bytes":null,"typed_full":0,"typed_all":0,"typed_long":0},
{"command":"books show","runs":5,"help_pages":0,"help_before":3,"refused":0,"failed":2,"p95_ms":2,"p95_out_bytes":86,"typed_full":0,"typed_all":0,"typed_long":0}
],"total":2,"summary":{"runs":6,"sessions":1,"callers":[],"since":"2026-10-04","skipped":0}}"#;

#[test]
fn a_figures_document_gives_each_command_s_runs_help_before_and_p95_output() {
    assert_eq!(
        used(FIGURES.as_bytes()),
        Some(vec![
            Used {
                command: "shelf".to_owned(),
                runs: 0,
                help_before: 0,
                p95_out_bytes: None,
            },
            Used {
                command: "books show".to_owned(),
                runs: 5,
                help_before: 3,
                p95_out_bytes: Some(86),
            },
        ])
    );
}

#[test]
fn output_that_is_not_a_figures_document_gives_none() {
    let other = FIGURES.replace("crumbkit/self-figures-list/v1", "crumbkit/self-usage/v1");

    assert_eq!(used(other.as_bytes()), None);
    assert_eq!(used(DOCUMENT.as_bytes()), None);
}

// The test runs a program that Windows lacks.
#[cfg(unix)]
#[test]
fn a_tool_without_self_figures_list_fails_with_no_usage_figures() {
    let tool = Tool::new(Path::new("/bin/sh"), &std::env::temp_dir()).unwrap();

    // `sh self figures list ...` cannot open a script named `self`.
    let error = tool
        .figures(Path::new("/work/usage.jsonl"), Some("1d"))
        .unwrap_err();

    assert_eq!(code(&error), "crumbkit::weight::no_usage_figures");
    assert_eq!(
        error.to_string(),
        "`sh self figures list --all --json --log /work/usage.jsonl --since 1d` prints no self-figures-list/v1 document, so the usage figures cannot be read"
    );
}

// The test runs a program that Windows lacks.
#[cfg(unix)]
#[test]
fn each_run_has_only_the_xdg_variables_each_pointing_at_a_directory_that_exists() {
    let tool = Tool::new(Path::new("/usr/bin/env"), &std::env::temp_dir()).unwrap();

    let output = tool.run(&[]).unwrap();

    let text = String::from_utf8(output.stdout).unwrap();
    let mut names = Vec::new();
    for line in text.lines() {
        let (name, value) = line.split_once('=').unwrap();
        assert!(Path::new(value).is_dir(), "{line}");
        assert!(
            value.starts_with(tool.xdg.path().to_str().unwrap()),
            "{line}"
        );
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

// The test runs a program that Windows lacks.
#[cfg(unix)]
#[test]
fn a_help_page_weighs_the_bytes_the_run_writes_to_standard_output() {
    let tool = Tool::new(Path::new("/bin/echo"), &std::env::temp_dir()).unwrap();

    // `/bin/echo books -h` prints `books -h` and a newline.
    assert_eq!(tool.help_bytes(&path("echo books"), "-h").unwrap(), 9);
}

// The test runs a program that Windows lacks.
#[cfg(unix)]
#[test]
fn a_help_run_that_exits_with_a_failure_fails_with_help_failed() {
    let tool = Tool::new(Path::new("/bin/sh"), &std::env::temp_dir()).unwrap();

    // `sh no-such-script --help` cannot open the script and exits with 127.
    let error = tool
        .help_bytes(&path("sh no-such-script"), "--help")
        .unwrap_err();

    assert_eq!(code(&error), "crumbkit::weight::help_failed");
    assert!(
        error
            .to_string()
            .starts_with("`sh no-such-script --help` exited with "),
        "{error}"
    );
}

// The test runs a program that Windows lacks.
#[cfg(unix)]
#[test]
fn a_tool_without_commands_list_fails_with_no_commands_list() {
    let tool = Tool::new(Path::new("/bin/sh"), &std::env::temp_dir()).unwrap();

    // `sh commands list ...` cannot open a script named `commands`.
    let error = tool.commands().unwrap_err();

    assert_eq!(code(&error), "crumbkit::tool::no_commands_list");
    assert_eq!(
        error.to_string(),
        "`sh commands list --all --json --full` prints no commands-list/v1 document, so the tool's commands cannot be read"
    );
}

// The test runs a program that Windows lacks.
#[cfg(unix)]
#[test]
fn a_tool_whose_commands_list_prints_a_document_the_reader_refuses_fails_with_commands_list_refused()
 {
    let tool = Tool::new(Path::new("/bin/echo"), &std::env::temp_dir()).unwrap();

    // `/bin/echo commands list --all --json --full` succeeds and prints its
    // words, which are not a commands-list/v1 document.
    let error = tool.commands().unwrap_err();

    assert_eq!(code(&error), "crumbkit::tool::commands_list_refused");
    assert_eq!(
        error.to_string(),
        "`echo commands list --all --json --full` prints no whole commands-list/v1 document, so the tool's commands cannot be read: the input is not the document that `commands list --all --json --full` prints"
    );
}

#[test]
fn xdg_directories_that_cannot_be_created_fail_with_no_temp_dir() {
    let error = Tool::new(Path::new("/bin/sh"), Path::new("/nonexistent/tmp"))
        .err()
        .unwrap();

    assert_eq!(code(&error), "crumbkit::tool::no_temp_dir");
}

#[test]
fn a_binary_that_cannot_start_fails_with_tool_unavailable() {
    let tool = Tool::new(Path::new("/nonexistent/shelf"), &std::env::temp_dir()).unwrap();

    let error = tool.help_bytes(&path("shelf"), "-h").unwrap_err();

    assert_eq!(code(&error), "crumbkit::tool::tool_unavailable");
}

// The test runs a program that Windows lacks.
#[cfg(unix)]
#[test]
fn a_commands_list_run_that_succeeds_gives_the_bytes_it_prints() {
    let tool = Tool::new(Path::new("/bin/echo"), &std::env::temp_dir()).unwrap();

    // `/bin/echo commands list --all --json --full` prints its words.
    assert_eq!(
        tool.document().unwrap(),
        b"commands list --all --json --full\n"
    );
}

// The test runs a program that Windows lacks.
#[cfg(unix)]
#[test]
fn a_commands_list_run_that_fails_gives_no_document() {
    let tool = Tool::new(Path::new("/bin/sh"), &std::env::temp_dir()).unwrap();

    let error = tool.document().unwrap_err();

    assert_eq!(code(&error), "crumbkit::tool::no_commands_list");
}

// The test writes a shell script, which Windows cannot run.
#[cfg(unix)]
#[test]
fn a_cargo_subcommand_runs_with_its_subcommand_word_first_as_cargo_runs_it() {
    use std::os::unix::fs::PermissionsExt as _;

    // A script, because a link to `/bin/echo` named `cargo-shelf` is no echo
    // where `/bin/echo` is a multicall binary that reads its own name.
    let dir = tempfile::tempdir().unwrap();
    let binary = dir.path().join("cargo-shelf");
    #[expect(
        clippy::disallowed_methods,
        reason = "the test writes the script that stands for a cargo subcommand"
    )]
    std::fs::write(&binary, "#!/bin/sh\necho \"$@\"\n").unwrap();
    std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o755)).unwrap();
    let tool = Tool::new(&binary, &std::env::temp_dir()).unwrap();

    assert_eq!(
        tool.document().unwrap(),
        b"shelf commands list --all --json --full\n"
    );
    assert_eq!(
        tool.commands_line(),
        "cargo shelf commands list --all --json --full"
    );
}

// The test runs a program that Windows lacks.
#[cfg(unix)]
#[test]
fn each_run_happens_in_the_current_folder_so_a_tool_reads_the_folder_it_was_checked_in() {
    let tool = Tool::new(Path::new("/bin/pwd"), &std::env::temp_dir()).unwrap();

    let output = tool.run(&["-P".to_owned()]).unwrap();

    let printed = String::from_utf8(output.stdout).unwrap();
    assert_eq!(Path::new(printed.trim_end()), current_dir());
}

/// Writes `text` to the file at `path`, for a fixture that the test owns.
#[cfg(unix)]
fn write(path: impl AsRef<Path>, text: impl AsRef<[u8]>) {
    #[expect(
        clippy::disallowed_methods,
        reason = "the test writes fixtures into its own temporary folder"
    )]
    std::fs::write(path, text).unwrap();
}

/// Creates the folder at `path` and its parents, for a fixture that the
/// test owns.
#[cfg(unix)]
fn make_dir(path: impl AsRef<Path>) {
    #[expect(
        clippy::disallowed_methods,
        reason = "the test creates fixtures in its own temporary folder"
    )]
    std::fs::create_dir_all(path).unwrap();
}

/// Returns the canonical path of the test's current folder.
#[cfg(unix)]
fn current_dir() -> std::path::PathBuf {
    #[expect(
        clippy::disallowed_methods,
        reason = "the test compares the tool's folder with its own"
    )]
    std::env::current_dir().unwrap().canonicalize().unwrap()
}

/// Writes an executable file called `name` into `dir`.
#[cfg(unix)]
fn executable(dir: &Path, name: &str) {
    use std::os::unix::fs::PermissionsExt as _;

    let path = dir.join(name);
    write(&path, "#!/bin/sh\n");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

#[cfg(unix)]
#[test]
fn an_installed_tool_is_the_first_executable_of_its_name_in_the_folders_of_path() {
    let first = tempfile::tempdir().unwrap();
    let second = tempfile::tempdir().unwrap();
    executable(second.path(), "shelf");
    // A file that is not executable is no program.
    write(first.path().join("shelf"), "");
    let path = std::env::join_paths([first.path(), second.path()]).unwrap();

    assert_eq!(find("shelf", &path), Some(second.path().join("shelf")));
    assert_eq!(find("till", &path), None);
}

#[cfg(unix)]
#[test]
fn a_name_with_a_path_separator_or_no_letters_names_no_installed_tool() {
    let dir = tempfile::tempdir().unwrap();
    executable(dir.path(), "shelf");
    let inner = dir.path().join("bin");
    make_dir(&inner);
    executable(&inner, "shelf");
    let path = std::env::join_paths([dir.path()]).unwrap();

    for name in ["bin/shelf", "./shelf", "", ".", ".."] {
        assert_eq!(find(name, &path), None, "{name}");
    }
}

#[cfg(unix)]
#[test]
fn a_relative_or_empty_folder_of_path_is_skipped_even_when_it_holds_the_tool() {
    let dir = tempfile::tempdir().unwrap();
    executable(dir.path(), "shelf");
    // The same folder, named relative to the current folder.
    let here = current_dir();
    let up = "../".repeat(here.components().count() - 1);
    let target = dir.path().canonicalize().unwrap();
    let relative = format!("{up}{}", target.strip_prefix("/").unwrap().display());
    assert!(Path::new(&relative).join("shelf").is_file());

    for path in [
        relative.clone(),
        format!(":{relative}"),
        format!("{relative}:"),
    ] {
        assert_eq!(find("shelf", std::ffi::OsStr::new(&path)), None, "{path}");
    }
}

#[test]
fn a_name_that_is_not_on_path_fails_naming_it() {
    let error = super::installed("no-such-tool-of-crumbkit").unwrap_err();

    assert_eq!(code(&error), "crumbkit::tool::not_installed");
    assert_eq!(
        error.to_string(),
        "no program called `no-such-tool-of-crumbkit` is on PATH"
    );
}

/// Returns a tool whose binary is `/bin/sh`, whose runs stop at `bounds`.
#[cfg(unix)]
fn shell_within(bounds: crate::bounded::Bounds) -> Tool {
    Tool::within(Path::new("/bin/sh"), &std::env::temp_dir(), bounds).unwrap()
}

// The test runs a program that Windows lacks.
#[cfg(unix)]
#[test]
fn a_tool_that_never_exits_is_stopped_at_the_deadline_and_fails_with_run_timed_out() {
    let tool = shell_within(crate::bounded::Bounds::new(
        1024,
        std::time::Duration::from_millis(200),
    ));
    let started = std::time::Instant::now();

    let error = tool
        .run(&["-c".to_owned(), "exec /bin/sleep 30".to_owned()])
        .unwrap_err();

    assert_eq!(code(&error), "crumbkit::tool::run_timed_out");
    assert!(started.elapsed() < std::time::Duration::from_secs(20));
    assert_eq!(
        error.to_string(),
        "`sh -c 'exec /bin/sleep 30'` ran longer than 0.2 seconds, so cargo crumbkit stopped it"
    );
}

// The test runs a program that Windows lacks.
#[cfg(unix)]
#[test]
fn a_tool_that_prints_past_the_limit_is_stopped_and_fails_with_run_output_limit() {
    let tool = shell_within(crate::bounded::Bounds::new(
        1000,
        std::time::Duration::from_secs(30),
    ));

    let error = tool
        .run(&[
            "-c".to_owned(),
            "while :; do echo aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa; done".to_owned(),
        ])
        .unwrap_err();

    assert_eq!(code(&error), "crumbkit::tool::run_output_limit");
    assert!(
        error.to_string().ends_with(
            "printed more than 1000 bytes to standard output, so cargo crumbkit stopped it"
        ),
        "{error}"
    );
}

#[test]
fn a_command_line_quotes_each_word_that_a_shell_would_split_and_leaves_plain_words_as_they_are() {
    assert_eq!(
        quoted_line([
            "shelf",
            "self",
            "figures",
            "list",
            "--log",
            "/work/usage log.jsonl"
        ]),
        "shelf self figures list --log '/work/usage log.jsonl'"
    );
    assert_eq!(quoted_line(["shelf", "books", "-h"]), "shelf books -h");
    assert_eq!(
        quoted_line(["shelf", "commands", "list", "--all", "--json", "--full"]),
        "shelf commands list --all --json --full"
    );
}

// The test runs a program that Windows lacks.
#[cfg(unix)]
#[test]
fn a_log_path_with_a_space_is_quoted_in_the_line_that_no_usage_figures_names() {
    let tool = Tool::new(Path::new("/bin/sh"), &std::env::temp_dir()).unwrap();

    let error = tool
        .figures(Path::new("/work/usage log.jsonl"), None)
        .unwrap_err();

    assert_eq!(
        error.to_string(),
        "`sh self figures list --all --json --log '/work/usage log.jsonl'` prints no self-figures-list/v1 document, so the usage figures cannot be read"
    );
}
