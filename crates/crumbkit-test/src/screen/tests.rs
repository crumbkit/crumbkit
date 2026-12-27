use super::{full_form, is_count_line, rows};

#[test]
fn a_line_of_80_characters_takes_one_row_and_one_of_81_takes_two() {
    assert_eq!(rows(&format!("{}\n", "a".repeat(80))), 1);
    assert_eq!(rows(&format!("{}\n", "a".repeat(81))), 2);
}

#[test]
fn an_empty_line_takes_one_row_and_an_empty_text_takes_none() {
    assert_eq!(rows("\n"), 1);
    assert_eq!(rows("a\n\nb\n"), 3);
    assert_eq!(rows(""), 0);
}

#[test]
fn a_last_line_without_a_line_feed_still_counts() {
    assert_eq!(rows("a\nb"), 2);
}

#[test]
fn colour_codes_take_no_columns() {
    let line = format!("\u{1b}[1m{}\u{1b}[0m\n", "a".repeat(80));
    assert_eq!(rows(&line), 1);
}

#[test]
fn each_form_of_the_count_line_is_a_count_line() {
    assert!(is_count_line(
        "2 of 8 books; `shelf books list --all` prints every one"
    ));
    assert!(is_count_line(
        "2 of 8; `shelf books list --all` prints every one"
    ));
    assert!(is_count_line(
        "2 of at least 100 records; `shelf records list --all` prints 100 of them"
    ));
    assert!(is_count_line(
        "2 books, and more match; `shelf books list --all` prints every one"
    ));
    assert!(is_count_line("100 records, and more match"));
}

#[test]
fn the_footer_that_the_count_line_replaced_is_not_a_count_line() {
    assert!(!is_count_line(
        "Showing 2 of 8 books. --all shows every one."
    ));
    assert!(!is_count_line(
        "2 of 8 books; `shelf books list` prints every one"
    ));
    assert!(!is_count_line("note: no books match"));
    assert!(!is_count_line(""));
}

#[test]
fn a_flag_that_asks_for_the_full_form_is_full_form_with_or_without_a_value() {
    assert!(full_form("--all"));
    assert!(full_form("--fields=id"));
    assert!(full_form("--json"));
    assert!(!full_form("-h"));
    assert!(!full_form("--limit"));
}

#[cfg(unix)]
mod runs {
    use clap::{Arg, ArgAction, Command};
    use crumbkit::help::{Example, Help, Leaf};
    use crumbkit::{Document, Listing, Row, Tool};
    use schemars::JsonSchema;
    use serde::Serialize;

    use crate::allow::{Allow, Allowances, Rule};
    use crate::examples::Examples;
    use crate::temp::TempDir;

    /// One book of the stand-in tool's listing.
    #[derive(Serialize, JsonSchema)]
    struct Book {
        id: u32,
    }

    impl Row for Book {
        const COLUMNS: &'static [&'static str] = &["id"];
    }

    const BOOKS: Document<Listing<Book>> = Document::new("sh", "books", 1, "The books.");

    /// A script that prints `count` lines on standard output.
    const TWENTY_THREE: &[&str] = &["seq 23"];
    const TWENTY_TWO: &[&str] = &["seq 22"];

    /// A listing that prints the count line after one row, and a document
    /// that leaves rows out with `--json`.
    const COUNTED: &[&str] = &[
        r#"case "$*" in *--json*) echo '{"schema":"sh.books.v1","data":[{"id":1}],"total":3,"truncated":true}';; *) echo ID; echo 1; echo '1 of 3 books; `sh -c --all` prints every one' >&2;; esac"#,
        "sh",
    ];

    /// A listing that prints the footer that the count line replaced.
    const FOOTER: &[&str] = &[
        r#"case "$*" in *--json*) echo '{"schema":"sh.books.v1","data":[{"id":1}],"total":3,"truncated":true}';; *) echo ID; echo 1; echo 'Showing 1 of 3 books. --all shows every one.' >&2;; esac"#,
        "sh",
    ];

    /// A listing whose fixture holds one row, so nothing is left out.
    const ONE_ROW: &[&str] = &[
        r#"case "$*" in *--json*) echo '{"schema":"sh.books.v1","data":[{"id":1}],"total":1,"truncated":false}';; *) echo ID; echo 1;; esac"#,
        "sh",
    ];

    /// Returns `sh -c`, with crumbkit's Page flags when `paged` is true.
    fn sh(paged: bool) -> Command {
        let mut c = Command::new("-c");
        if paged {
            c = c
                .arg(Arg::new("limit").long("limit").num_args(1))
                .arg(Arg::new("all").long("all").action(ArgAction::SetTrue));
        }
        Command::new("sh").subcommand(c)
    }

    /// Runs the check on `tool` and `command` with `allow`, and returns
    /// its problems and the problems of the opt-outs.
    fn check(command: &Command, tool: &Tool, allow: &[Allow]) -> Vec<String> {
        check_binary("/bin/sh", command, tool, allow)
    }

    /// Runs the check as [`check`] does, with `binary` as the tool's binary.
    fn check_binary(binary: &str, command: &Command, tool: &Tool, allow: &[Allow]) -> Vec<String> {
        check_skipping(binary, command, tool, allow, &[])
    }

    /// Runs the check as [`check_binary`] does, with `skip` as the
    /// opt-outs of the examples.
    fn check_skipping(
        binary: &str,
        command: &Command,
        tool: &Tool,
        allow: &[Allow],
        skip: &[Allow],
    ) -> Vec<String> {
        let goldens = TempDir::new("screen-goldens").unwrap();
        let dir = goldens.path().display().to_string();
        let examples = Examples::new(binary, &dir).allow(skip);
        let mut allowances = Allowances::new(allow, &[Rule::OneScreen]);
        let mut problems = super::super::check(
            command,
            tool,
            &examples,
            &mut allowances,
            crate::runs::TIMEOUT,
        );
        allowances.finish(command, &mut problems);
        problems
    }

    #[test]
    fn an_example_that_prints_23_rows_fails_and_one_that_prints_22_passes() {
        const LONG: Tool =
            Tool::new()
                .help(Help::new().leaves(&[
                    Leaf::new(&["-c"]).examples(&[Example::new(TWENTY_THREE, "Count")]),
                ]));
        const SHORT: Tool = Tool::new().help(
            Help::new()
                .leaves(&[Leaf::new(&["-c"]).examples(&[Example::new(TWENTY_TWO, "Count")])]),
        );

        let long = check(&sh(false), &LONG, &[]);
        let short = check(&sh(false), &SHORT, &[]);

        assert_eq!(long.len(), 1, "{long:?}");
        assert!(long[0].contains("prints 23 rows"), "{long:?}");
        assert_eq!(short, Vec::<String>::new());
    }

    #[test]
    fn an_opt_out_excuses_a_long_command_and_an_unused_one_fails() {
        const LONG: Tool =
            Tool::new()
                .help(Help::new().leaves(&[
                    Leaf::new(&["-c"]).examples(&[Example::new(TWENTY_THREE, "Count")]),
                ]));
        const SHORT: Tool = Tool::new().help(
            Help::new()
                .leaves(&[Leaf::new(&["-c"]).examples(&[Example::new(TWENTY_TWO, "Count")])]),
        );
        const ALLOW: &[Allow] = &[Allow::new(Rule::OneScreen, "-c", "A full-screen view.")];

        assert_eq!(check(&sh(false), &LONG, ALLOW), Vec::<String>::new());
        let unused = check(&sh(false), &SHORT, ALLOW);
        assert_eq!(unused.len(), 1, "{unused:?}");
        assert!(
            unused[0].contains("`screen/one-screen` for `sh -c` excuses no problem"),
            "{unused:?}"
        );
    }

    #[test]
    fn a_listing_that_ends_its_rows_with_the_count_line_passes() {
        const TOOL: Tool = Tool::new().help(
            Help::new().leaves(&[Leaf::new(&["-c"])
                .document(BOOKS)
                .examples(&[Example::new(COUNTED, "List")])]),
        );

        assert_eq!(check(&sh(true), &TOOL, &[]), Vec::<String>::new());
    }

    #[test]
    fn a_listing_that_ends_its_rows_with_the_old_footer_fails() {
        const TOOL: Tool = Tool::new().help(
            Help::new().leaves(&[Leaf::new(&["-c"])
                .document(BOOKS)
                .examples(&[Example::new(FOOTER, "List")])]),
        );

        let problems = check(&sh(true), &TOOL, &[]);

        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(
            problems[0].contains("is not the count line"),
            "{problems:?}"
        );
    }

    #[test]
    fn a_listing_without_the_page_flags_fails_once_and_is_not_asked_for_its_count_line() {
        const TOOL: Tool = Tool::new().help(
            Help::new().leaves(&[Leaf::new(&["-c"])
                .document(BOOKS)
                .examples(&[Example::new(ONE_ROW, "List")])]),
        );

        let problems = check(&sh(false), &TOOL, &[]);

        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(
            problems[0].contains("without crumbkit's Page flags"),
            "{problems:?}"
        );
    }

    #[test]
    fn an_opt_out_with_a_reason_excuses_a_listing_without_the_page_flags() {
        const TOOL: Tool = Tool::new().help(
            Help::new().leaves(&[Leaf::new(&["-c"])
                .document(BOOKS)
                .examples(&[Example::new(ONE_ROW, "List")])]),
        );
        const ALLOW: &[Allow] = &[Allow::new(
            Rule::OneScreen,
            "-c",
            "This list takes Page in the next release.",
        )];

        assert_eq!(check(&sh(false), &TOOL, ALLOW), Vec::<String>::new());
    }

    #[test]
    fn a_listing_none_of_whose_examples_leaves_rows_out_fails() {
        const TOOL: Tool = Tool::new().help(
            Help::new().leaves(&[Leaf::new(&["-c"])
                .document(BOOKS)
                .examples(&[Example::new(ONE_ROW, "List")])]),
        );

        let problems = check(&sh(true), &TOOL, &[]);

        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(
            problems[0].contains("no example that the check runs leaves rows out"),
            "{problems:?}"
        );
    }

    #[test]
    fn a_list_of_rows_fails_because_it_cannot_report_its_total() {
        const LIST: Document<Vec<Book>> = Document::new("sh", "books", 1, "The books.");
        const TOOL: Tool = Tool::new().help(
            Help::new().leaves(&[Leaf::new(&["-c"])
                .document(LIST)
                .examples(&[Example::new(TWENTY_TWO, "List")])]),
        );

        let problems = check(&sh(true), &TOOL, &[]);

        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(
            problems[0].contains("cannot report its total"),
            "{problems:?}"
        );
    }

    /// Builds a tool record whose four commands that report what they did
    /// or found print a listing, with one example of the words `$rows`.
    macro_rules! reports {
        ($rows:expr) => {
            Tool::new().help(
                Help::new().leaves(&[
                    Leaf::new(&["skills", "install"])
                        .document(OWN)
                        .examples(&[Example::new($rows, "Install")]),
                    Leaf::new(&["skills", "check"])
                        .document(OWN)
                        .examples(&[Example::new($rows, "Check")]),
                    Leaf::new(&["completion", "install"])
                        .document(OWN)
                        .examples(&[Example::new($rows, "Install")]),
                    Leaf::new(&["completion", "check"])
                        .document(OWN)
                        .examples(&[Example::new($rows, "Check")]),
                ]),
            )
        };
    }

    /// Returns `tool` with the four report commands, none of which takes
    /// crumbkit's Page flags.
    fn report_command() -> Command {
        Command::new("tool")
            .subcommand(
                Command::new("skills")
                    .subcommand(Command::new("install"))
                    .subcommand(Command::new("check")),
            )
            .subcommand(
                Command::new("completion")
                    .subcommand(Command::new("install"))
                    .subcommand(Command::new("check")),
            )
    }

    /// Writes a script that prints as many lines as its third argument
    /// says, and returns its directory and path.
    #[expect(
        clippy::disallowed_methods,
        reason = "the test writes the stand-in tool's script into its own temporary directory"
    )]
    fn counting_script() -> (TempDir, String) {
        use std::os::unix::fs::PermissionsExt;

        let dir = TempDir::new("screen-tool").unwrap();
        let path = dir.path().join("tool");
        std::fs::write(&path, "#!/bin/sh\nseq \"$3\"\n").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        let path = path.display().to_string();
        (dir, path)
    }

    #[test]
    fn crumbkits_report_commands_need_no_page_flags_but_fail_past_22_rows() {
        const SHORT: Tool = reports!(&["22"]);
        const LONG: Tool = reports!(&["23"]);
        let (_dir, tool) = counting_script();

        let short = check_binary(&tool, &report_command(), &SHORT, &[]);
        let long = check_binary(&tool, &report_command(), &LONG, &[]);

        assert_eq!(short, Vec::<String>::new());
        assert_eq!(long.len(), 4, "{long:?}");
        assert!(
            long.iter()
                .all(|problem| problem.contains("prints 23 rows")),
            "{long:?}"
        );
    }

    /// The examples' opt-out of `sh -c`, as a tool skips an example whose
    /// output changes every day.
    const SKIP: &[Allow] = &[Allow::new(Rule::Examples, "-c", "The output names today.")];

    #[test]
    fn an_examples_opt_out_skips_the_examples_and_keeps_the_page_check() {
        const TOOL: Tool = Tool::new().help(
            Help::new().leaves(&[Leaf::new(&["-c"])
                .document(BOOKS)
                .examples(&[Example::new(TWENTY_THREE, "List")])]),
        );

        let problems = check_skipping("/bin/sh", &sh(false), &TOOL, &[], SKIP);

        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(
            problems[0].contains("without crumbkit's Page flags"),
            "{problems:?}"
        );
    }

    #[test]
    fn a_listing_whose_every_example_is_opted_out_is_not_asked_for_its_count_line() {
        const TOOL: Tool = Tool::new().help(
            Help::new().leaves(&[Leaf::new(&["-c"])
                .document(BOOKS)
                .examples(&[Example::new(ONE_ROW, "List")])]),
        );
        const ONE: &[Allow] = &[Allow::example("-c", ONE_ROW, "The output names today.")];

        assert_eq!(
            check_skipping("/bin/sh", &sh(true), &TOOL, &[], SKIP),
            Vec::<String>::new()
        );
        assert_eq!(
            check_skipping("/bin/sh", &sh(true), &TOOL, &[], ONE),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_listing_without_examples_or_with_only_full_form_or_unprovided_ones_is_still_asked_for_its_count_line()
     {
        const BARE: Tool =
            Tool::new().help(Help::new().leaves(&[Leaf::new(&["-c"]).document(BOOKS)]));
        const FULL: Tool = Tool::new().help(
            Help::new().leaves(&[Leaf::new(&["-c"])
                .document(BOOKS)
                .examples(&[Example::new(&["--json"], "List")])]),
        );
        const NEEDS: Tool = Tool::new().help(
            Help::new().leaves(&[Leaf::new(&["-c"])
                .document(BOOKS)
                .examples(&[Example::new(ONE_ROW, "List").needs(&["network"])])]),
        );

        for tool in [&BARE, &FULL, &NEEDS] {
            let problems = check(&sh(true), tool, &[]);
            assert_eq!(problems.len(), 1, "{problems:?}");
            assert!(
                problems[0].contains("no example that the check runs leaves rows out"),
                "{problems:?}"
            );
        }
    }

    /// A built-in document, as crumbkit marks its own commands' documents.
    const OWN: Document<Listing<Book>> =
        Document::new("crumbkit", "books", 1, "The books.").built_in();

    /// Returns a command with `path` below `tool`.
    fn at(path: &[&'static str]) -> Command {
        path.iter()
            .rev()
            .fold(None::<Command>, |below, name| {
                let command = Command::new(*name);
                Some(match below {
                    Some(below) => command.subcommand(below),
                    None => command,
                })
            })
            .map_or_else(
                || Command::new("tool"),
                |top| Command::new("tool").subcommand(top),
            )
    }

    #[test]
    fn crumbkits_document_commands_are_never_measured_and_a_tools_own_one_is() {
        const BUILT_IN: Tool = Tool::new().help(
            Help::new().leaves(&[Leaf::new(&["schemas", "show"])
                .document(OWN)
                .examples(&[Example::new(&["23"], "Show")])]),
        );
        const OWN_TOOL: Tool = Tool::new().help(
            Help::new().leaves(&[Leaf::new(&["schemas", "show"])
                .document(BOOKS)
                .examples(&[Example::new(&["23"], "Show")])]),
        );
        let (_dir, tool) = counting_script();

        let built_in = check_binary(&tool, &at(&["schemas", "show"]), &BUILT_IN, &[]);
        let own = check_binary(&tool, &at(&["schemas", "show"]), &OWN_TOOL, &[]);

        assert_eq!(built_in, Vec::<String>::new());
        assert!(
            own.iter().any(|problem| problem.contains("prints 23 rows")),
            "{own:?}"
        );
    }

    #[test]
    fn a_tools_own_command_at_a_report_path_needs_page_and_crumbkits_mounted_one_does_not() {
        const OWN_TOOL: Tool = Tool::new().help(
            Help::new().leaves(&[Leaf::new(&["skills", "install"])
                .document(BOOKS)
                .examples(&[Example::new(&["--json"], "Install")])]),
        );
        const MOUNTED: Tool = Tool::new().help(
            Help::new().leaves(&[Leaf::new(&["crumbkit", "skills", "install"])
                .document(OWN)
                .examples(&[Example::new(&["--json"], "Install")])]),
        );

        let own = check(&at(&["skills", "install"]), &OWN_TOOL, &[]);
        let mounted = check(&at(&["crumbkit", "skills", "install"]), &MOUNTED, &[]);

        assert_eq!(own.len(), 1, "{own:?}");
        assert!(own[0].contains("without crumbkit's Page flags"), "{own:?}");
        assert_eq!(mounted, Vec::<String>::new());
    }
}
