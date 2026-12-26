//! Tests for `requested` and `completing_in`, the rule that keeps a
//! completion request from installing an observer, and for
//! `complete_to` and the words that it passes to the tool's builder.

use std::ffi::OsStr;

#[cfg(feature = "complete")]
use super::completing_in;
use super::requested;

#[test]
fn a_completion_variable_that_is_unset_empty_or_zero_is_no_request() {
    assert!(!requested(None));
    assert!(!requested(Some(OsStr::new(""))));
    assert!(!requested(Some(OsStr::new("0"))));
    assert!(requested(Some(OsStr::new("fish"))));
}

#[cfg(feature = "complete")]
#[test]
fn a_run_that_carries_the_completion_variable_that_the_tool_declared_is_completing() {
    let declared = super::complete_with("SHELF_COMPLETE", || {
        panic!("an ordinary run builds no command for completion")
    });
    let shell = || Some(std::ffi::OsString::from("fish"));

    assert!(declared.is_none());
    assert!(completing_in(|name| (name == "SHELF_COMPLETE")
        .then(shell)
        .flatten()));
    assert!(!completing_in(|name| (name == "COMPLETE")
        .then(shell)
        .flatten()));
}

// This test declares the same name as the one above, because `cargo test`
// runs both in one process and they share the process's declaration.
#[cfg(feature = "complete")]
#[test]
fn a_tool_that_declares_its_completion_variable_completes_under_that_name() {
    super::declare_completion_variable("SHELF_COMPLETE");
    let shell = || Some(std::ffi::OsString::from("fish"));

    assert_eq!(super::variable(), "SHELF_COMPLETE");
    assert!(completing_in(|name| (name == "SHELF_COMPLETE")
        .then(shell)
        .flatten()));
}

#[cfg(feature = "complete")]
#[test]
fn the_first_declaration_of_the_completion_variable_wins_in_either_order() {
    use std::sync::OnceLock;

    use super::declare_in;

    let first_own = OnceLock::new();
    declare_in(&first_own, "SHELF_COMPLETE");
    declare_in(&first_own, "COMPLETE");
    let first_default = OnceLock::new();
    declare_in(&first_default, "COMPLETE");
    declare_in(&first_default, "SHELF_COMPLETE");

    assert_eq!(first_own.get(), Some(&"SHELF_COMPLETE"));
    assert_eq!(first_default.get(), Some(&"COMPLETE"));
}

#[cfg(feature = "complete")]
mod answers {
    use std::ffi::OsStr;
    use std::io::{self, Write};
    use std::process::ExitCode;

    use clap::Command;

    use super::super::{VAR, complete_to};
    use crate::Sink;

    /// A tool named shelf with `books list`, which has the hidden alias
    /// `ls`, `books show` and `books remove`.
    fn tree() -> Command {
        Command::new("shelf").subcommand(
            Command::new("books")
                .subcommand(Command::new("list").alias("ls"))
                .subcommand(Command::new("show"))
                .subcommand(Command::new("remove")),
        )
    }

    /// Completes `words` against `command` for `shell`, as the shell runs
    /// `shelf -- <words>` with `COMPLETE` set, and returns the exit code,
    /// standard output and standard error.
    fn complete(command: Command, shell: &str, words: &[&str]) -> (ExitCode, String, String) {
        complete_with(command, VAR, shell, words)
    }

    /// Completes `words` as [`complete`] does, for a tool whose completion
    /// variable is `variable`.
    fn complete_with(
        command: Command,
        variable: &str,
        shell: &str,
        words: &[&str],
    ) -> (ExitCode, String, String) {
        let mut out = Vec::new();
        let mut err = Vec::new();
        let args = ["shelf", "--"].iter().chain(words);
        let code = complete_to(
            &mut Sink::new(&mut out, &mut err),
            variable,
            |_| command,
            OsStr::new(shell),
            args,
            None,
        );
        (
            code,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    }

    /// Returns the first column of each line of fish's candidates.
    fn values(out: &str) -> Vec<&str> {
        out.lines()
            .map(|line| line.split('\t').next().unwrap())
            .collect()
    }

    #[test]
    fn completion_leaves_out_a_command_that_the_tool_hid_at_run_time() {
        let command = tree().mut_subcommand("books", |books| {
            books.mut_subcommand("remove", |remove| remove.hide(true))
        });

        let (code, out, err) = complete(command, "fish", &["shelf", "books", ""]);

        assert_eq!(code, ExitCode::SUCCESS);
        let values = values(&out);
        assert!(values.contains(&"show"), "{out}");
        assert!(!values.contains(&"remove"), "{out}");
        assert_eq!(err, "");
    }

    #[test]
    fn a_registration_request_writes_the_shells_script_with_the_tools_name() {
        let (code, out, err) = complete(tree(), "/usr/bin/fish", &[]);

        assert_eq!(code, ExitCode::SUCCESS);
        assert!(out.starts_with("complete "), "{out}");
        assert!(out.contains("--command shelf"), "{out}");
        assert!(out.contains("COMPLETE=fish"), "{out}");
        assert_eq!(err, "");
    }

    #[test]
    fn a_registration_request_names_the_completion_variable_that_the_tool_declared() {
        let (code, out, err) = complete_with(tree(), "SHELF_COMPLETE", "fish", &[]);

        assert_eq!(code, ExitCode::SUCCESS);
        assert!(out.contains("SHELF_COMPLETE=fish"), "{out}");
        assert!(!out.contains(" COMPLETE=fish"), "{out}");
        assert_eq!(err, "");
    }

    #[test]
    fn a_registration_after_the_declaration_sets_the_declared_completion_variable() {
        super::super::declare_completion_variable("SHELF_COMPLETE");

        let (code, out, err) = complete_with(tree(), super::super::variable(), "fish", &[]);

        assert_eq!(code, ExitCode::SUCCESS);
        assert!(out.contains("SHELF_COMPLETE=fish"), "{out}");
        assert_eq!(err, "");
    }

    #[test]
    fn a_completion_for_an_unknown_shell_writes_nothing_and_returns_failure() {
        let (code, out, err) = complete(tree(), "tcsh", &["shelf", ""]);

        assert_eq!(code, ExitCode::FAILURE);
        assert_eq!(out, "");
        assert_eq!(err, "");
    }

    /// A writer that fails every write.
    struct Broken;

    impl Write for Broken {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::Error::other("the disk is full"))
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn a_completion_whose_write_fails_writes_nothing_to_standard_error() {
        let mut err = Vec::new();
        let args = ["shelf", "--", "shelf", ""];

        let code = complete_to(
            &mut Sink::new(Broken, &mut err),
            VAR,
            |_| tree(),
            OsStr::new("fish"),
            args,
            None,
        );

        assert_eq!(code, ExitCode::FAILURE);
        assert_eq!(err, b"");
    }
}

#[cfg(feature = "complete")]
mod words {
    use std::ffi::{OsStr, OsString};
    use std::process::ExitCode;

    use clap::{Arg, Command};

    use super::super::{VAR, complete_to};
    use crate::Sink;

    /// Builds shelf with a global `-C <DIR>` and one subcommand for the
    /// directory that `words` choose with `-C`, such as `archive-books` for
    /// `-C archive`, as a tool builds completers for a directory that the
    /// caller chose earlier on the line.
    fn for_directory(words: &[OsString]) -> Command {
        let directory = words
            .iter()
            .position(|word| word == "-C")
            .and_then(|position| words.get(position + 1))
            .map_or("current".to_owned(), |word| {
                word.to_string_lossy().into_owned()
            });
        Command::new("shelf")
            .arg(Arg::new("dir").short('C').global(true))
            .subcommand(Command::new(format!("{directory}-books")))
    }

    /// Completes `args` with a builder that records the words it receives
    /// and builds [`for_directory`], and returns the exit code, standard
    /// output and the recorded words.
    fn complete(args: &[&str]) -> (ExitCode, String, Option<Vec<OsString>>) {
        let mut out = Vec::new();
        let mut received = None;
        let code = complete_to(
            &mut Sink::new(&mut out, Vec::new()),
            VAR,
            |words| {
                received = Some(words.to_vec());
                for_directory(words)
            },
            OsStr::new("fish"),
            args,
            None,
        );
        (code, String::from_utf8(out).unwrap(), received)
    }

    #[test]
    fn a_completion_builds_the_command_from_the_words_after_the_program_name() {
        let (code, out, received) = complete(&["shelf", "--", "shelf", "-C", "archive", ""]);

        assert_eq!(code, ExitCode::SUCCESS);
        assert_eq!(
            received,
            Some(vec![
                OsString::from("-C"),
                OsString::from("archive"),
                OsString::new()
            ])
        );
        assert!(
            out.lines().any(|line| line.starts_with("archive-books")),
            "{out}"
        );
    }

    #[test]
    fn a_registration_request_builds_the_command_from_no_words() {
        let (code, _, received) = complete(&["shelf", "--"]);

        assert_eq!(code, ExitCode::SUCCESS);
        assert_eq!(received, Some(Vec::new()));
    }
}
