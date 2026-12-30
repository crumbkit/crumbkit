//! Tests for the failures' messages and next steps.

use std::io;
use std::path::PathBuf;

use crumbkit::{Failure as _, Program, Recovery};

use crumbkit_markdown::render;

use super::{DocsError, SkillError, ToolError, WeighError};

/// Returns the message and the hint of `error`.
fn rendered(error: &impl crumbkit::Failure) -> (String, String) {
    let Recovery::Hint(hint) = error.recovery() else {
        panic!("{error} has a next step other than a hint");
    };
    (error.to_string(), hint)
}

/// Returns an I/O error of the kind `NotFound`.
fn not_found() -> io::Error {
    io::Error::from(io::ErrorKind::NotFound)
}

#[test]
fn every_failure_of_building_and_running_the_tool_names_what_failed_and_hints_at_what_to_change() {
    let cases = [
        (
            ToolError::CargoUnavailable {
                cargo: "cargo".to_owned(),
                error: not_found(),
            },
            "cargo cannot start as `cargo`",
            "run cargo crumbkit through cargo, which sets CARGO to its own path",
        ),
        (
            ToolError::NoTempDir { error: not_found() },
            "the temporary XDG directories for the tool's runs cannot be created",
            "make the system's temporary directory writable, or set TMPDIR to one that is",
        ),
        (
            ToolError::ToolUnavailable {
                binary: PathBuf::from("/work/target/debug/shelf"),
                error: not_found(),
            },
            "the binary /work/target/debug/shelf cannot start",
            "check that the binary runs on this machine",
        ),
        (
            ToolError::NoCommandsList {
                line: "shelf commands list --all --json --full".to_owned(),
            },
            "`shelf commands list --all --json --full` prints no commands-list/v1 document, so the tool's commands cannot be read",
            "add a `commands list` command at the tool's root that takes crumbkit::commands::CommandsList, as the crumbkit::commands module shows",
        ),
        (
            ToolError::CommandsListRefused {
                line: "shelf commands list --all --json --full".to_owned(),
                reason: "the document holds 1 of 3 commands".to_owned(),
            },
            "`shelf commands list --all --json --full` prints no whole commands-list/v1 document, so the tool's commands cannot be read: the document holds 1 of 3 commands",
            "run `shelf commands list --all --json --full` to see the document, and make the tool's `commands list` print every command in one document of its own component, as the cause says",
        ),
        (
            ToolError::NotInstalled {
                name: "shelf".to_owned(),
            },
            "no program called `shelf` is on PATH",
            "install shelf, or add the folder that holds it to PATH",
        ),
    ];

    for (error, message, hint) in cases {
        assert_eq!(rendered(&error), (message.to_owned(), hint.to_owned()));
    }
}

/// The program that builds the tool's binary.
const CARGO: Program = Program::new("cargo");

#[test]
fn a_failed_build_offers_cargo_build_of_the_binary_as_a_program_step_and_keeps_how_cargo_exited() {
    let error = ToolError::BuildFailed {
        bin: "shelf".to_owned(),
        status: "exit status: 101".to_owned(),
    };

    assert_eq!(
        error.recovery(),
        Recovery::program(CARGO, ["build", "--workspace", "--bin", "shelf"])
    );
    assert_eq!(
        error.to_string(),
        "`cargo build --workspace --bin shelf` exited with exit status: 101"
    );
}

#[test]
fn a_build_without_the_binary_offers_cargo_build_with_json_messages_as_a_program_step() {
    let error = ToolError::NoBinary {
        bin: "shelf".to_owned(),
    };

    assert_eq!(
        error.recovery(),
        Recovery::program(
            CARGO,
            [
                "build",
                "--workspace",
                "--bin",
                "shelf",
                "--message-format",
                "json"
            ]
        )
    );
    assert_eq!(
        error.to_string(),
        "cargo built no executable for the binary shelf"
    );
}

#[test]
fn a_binary_name_with_a_space_is_one_argument_of_the_program_step() {
    let error = ToolError::BuildFailed {
        bin: "my tool".to_owned(),
        status: "exit status: 101".to_owned(),
    };

    assert_eq!(
        error.recovery(),
        Recovery::program(CARGO, ["build", "--workspace", "--bin", "my tool"])
    );
}

#[test]
fn every_failure_of_weigh_names_what_failed_and_hints_at_what_to_change() {
    let cases = [
        (
            WeighError::HelpFailed {
                line: "shelf books -h".to_owned(),
                status: "exit status: 2".to_owned(),
            },
            "`shelf books -h` exited with exit status: 2",
            "run `shelf books -h` to see the failure",
        ),
        (
            WeighError::GoldenUnreadable {
                path: PathBuf::from("tests/golden/examples/shelf-books-list.txt"),
                error: not_found(),
            },
            "the golden file tests/golden/examples/shelf-books-list.txt cannot be read",
            "make the golden directory readable, or pass --goldens another directory",
        ),
        (
            WeighError::NoUsageFigures {
                line: "shelf self figures list --all --json --log usage.jsonl".to_owned(),
            },
            "`shelf self figures list --all --json --log usage.jsonl` prints no self-figures-list/v1 document, so the usage figures cannot be read",
            "run `shelf self figures list --all --json --log usage.jsonl` to see the failure; a tool needs a `self figures list` command that takes crumbkit_usage::SelfFigures, as shelf's shows",
        ),
        (
            WeighError::NoStateDir,
            "the usage log cannot be found, because the XDG state directory cannot be found",
            "set HOME or XDG_STATE_HOME, or pass --log the usage log",
        ),
    ];

    for (error, message, hint) in cases {
        assert_eq!(rendered(&error), (message.to_owned(), hint.to_owned()));
    }
}

#[test]
fn every_failure_of_docs_names_what_failed_and_hints_at_what_to_change() {
    let cases = [
        (
            DocsError::Unrenderable {
                line: "shelf commands list --all --json --full".to_owned(),
                error: render(b"{}").unwrap_err(),
            },
            "the reference cannot be written from the document that `shelf commands list --all --json --full` prints",
            "run `shelf commands list --all --json --full` to see the document, and change the tool's help as the cause says",
        ),
        (
            DocsError::WriteFailed {
                path: PathBuf::from("examples/shelf/docs/commands.md"),
                error: not_found(),
            },
            "the reference cannot be written to examples/shelf/docs/commands.md",
            "make the file's directory writable, or pass --out another file",
        ),
    ];

    for (error, message, hint) in cases {
        assert_eq!(rendered(&error), (message.to_owned(), hint.to_owned()));
    }
}

#[test]
fn a_skill_file_that_cannot_be_read_names_the_file_and_hints_at_another() {
    let error = SkillError::Unreadable {
        path: PathBuf::from("skill/SKILL.md"),
        error: not_found(),
    };

    assert_eq!(
        crumbkit::Spelling::COLONS.spell(error.code()),
        "crumbkit::skill::unreadable"
    );
    assert_eq!(
        rendered(&error),
        (
            "the skill file skill/SKILL.md cannot be read".to_owned(),
            "make the file readable, or pass --skill another file".to_owned()
        )
    );
}

#[test]
fn every_failure_of_skill_draft_names_its_code_what_failed_and_what_to_change() {
    let cases = [
        (
            SkillError::Unclosed {
                path: PathBuf::from("skill/SKILL.md"),
                section: "jobs",
                line: 12,
            },
            "crumbkit::skill::unclosed_section",
            "the jobs section that starts on line 12 of skill/SKILL.md has no end marker",
            "add the line <!-- /crumbkit:generated jobs --> where the section ends",
        ),
        (
            SkillError::WriteFailed {
                path: PathBuf::from("skill/SKILL.md"),
                error: not_found(),
            },
            "crumbkit::skill::write_failed",
            "the skill file skill/SKILL.md cannot be written",
            "make the file's directory writable, or pass --skill another file",
        ),
        (
            SkillError::UsageUnreadable {
                path: PathBuf::from("usage/a.jsonl"),
                error: not_found(),
            },
            "crumbkit::usage::unreadable",
            "the usage at usage/a.jsonl cannot be read",
            "make the path readable, or pass --usage another directory",
        ),
        (
            SkillError::SharedRoot {
                root: "shelf".to_owned(),
                first: "shelf".to_owned(),
                second: "shelf-next".to_owned(),
            },
            "crumbkit::skill::shared_root",
            "the tools shelf and shelf-next both read command lines that start with `shelf`",
            "pass --installed for only one of shelf and shelf-next",
        ),
        (
            SkillError::VersionSkew {
                found: "0.9.5".to_owned(),
                oldest: "0.10.0",
                newest: "0.10.1",
            },
            "crumbkit::skill::version_skew",
            "the tool depends on crumbkit 0.9.5, and the lists section describes crumbkit 0.10.0 to 0.10.1",
            "install the cargo-crumbkit release that matches crumbkit 0.9.5, or move the tool to a crumbkit release from 0.10.0 to 0.10.1",
        ),
        (
            SkillError::VersionUnknown {
                reason: "the package shelf has no direct dependency on crumbkit".to_owned(),
            },
            "crumbkit::skill::version_unknown",
            "cargo crumbkit cannot find the crumbkit release that the tool depends on: the package shelf has no direct dependency on crumbkit",
            "run cargo metadata --format-version 1 in the workspace, and give the binary's package a direct dependency on crumbkit",
        ),
    ];

    for (error, code, message, hint) in cases {
        assert_eq!(crumbkit::Spelling::COLONS.spell(error.code()), code);
        assert_eq!(rendered(&error), (message.to_owned(), hint.to_owned()));
    }
}

#[test]
fn a_failure_to_build_or_run_the_tool_keeps_its_code_and_message_in_weigh_docs_and_skill_check() {
    let tool = || ToolError::NoBinary {
        bin: "shelf".to_owned(),
    };
    let weigh = WeighError::from(tool());
    let docs = DocsError::from(tool());
    let skill = SkillError::from(tool());

    for (code, message) in [
        (weigh.code(), weigh.to_string()),
        (docs.code(), docs.to_string()),
        (skill.code(), skill.to_string()),
    ] {
        assert_eq!(code, tool().code());
        assert_eq!(message, "cargo built no executable for the binary shelf");
    }
    assert_eq!(weigh.recovery(), tool().recovery());
    assert_eq!(docs.recovery(), tool().recovery());
    assert_eq!(skill.recovery(), tool().recovery());
}
