use super::{check_source, package_problems};
use crate::temp::TempDir;

/// Returns `rest` after the package's `src` folder and the path
/// separator of the system, such as `src/main.rs:2: ` on Unix and
/// `src\main.rs:2: ` on Windows, as a problem of a package's file names it.
fn in_src(rest: &str) -> String {
    format!("src{}{rest}", std::path::MAIN_SEPARATOR)
}

/// Returns the problems of `source`, as the file `src/main.rs`.
fn problems(source: &str) -> Vec<String> {
    check_source("src/main.rs", source)
}

#[test]
fn a_start_whose_reason_has_no_mark_fails_with_its_file_and_line() {
    let found = problems(
        r#"
fn build() {
    #[expect(clippy::disallowed_methods, reason = "this module owns the build")]
    let status = Command::new("cargo").status();
}
"#,
    );

    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].starts_with("src/main.rs:3: "), "{found:?}");
    assert!(found[0].contains("`no limit: <why>`"), "{found:?}");
    assert!(found[0].contains("`own limit: <how>`"), "{found:?}");
}

#[test]
fn a_start_whose_reason_has_either_mark_passes() {
    for mark in [
        "no limit: the service runs until the tool ends",
        "own limit: it kills the child after a minute",
    ] {
        let source = format!(
            r#"
#[expect(clippy::disallowed_methods, reason = "{mark}")]
fn build() {{
    let child = Command::new("cargo").spawn();
}}
"#
        );
        assert_eq!(problems(&source), Vec::<String>::new(), "{mark}");
    }
}

#[test]
fn a_mark_with_nothing_after_it_fails() {
    let found = problems(
        r#"
#[allow(clippy::disallowed_methods, reason = "no limit:")]
fn build() {
    let output = Command::new("cargo").output();
}
"#,
    );

    assert_eq!(found.len(), 1, "{found:?}");
}

#[test]
fn a_start_in_test_code_is_skipped() {
    let source = r#"
#[cfg(test)]
mod tests {
    #[expect(clippy::disallowed_methods, reason = "the test runs the binary")]
    fn run() {
        let status = Command::new("sh").status();
    }
}

#[test]
#[expect(clippy::disallowed_methods, reason = "the test runs the binary")]
fn runs() {
    let status = Command::new("sh").status();
}
"#;
    assert_eq!(problems(source), Vec::<String>::new());
}

#[test]
fn an_http_status_with_no_attribute_is_ignored() {
    let source = r"
fn fetch(response: Response) -> u16 {
    response.status()
}
";
    assert_eq!(problems(source), Vec::<String>::new());
}

#[test]
fn an_attribute_for_another_effect_that_covers_no_start_is_ignored() {
    let source = r#"
#[expect(clippy::disallowed_methods, reason = "the module owns the environment")]
fn home() -> Option<OsString> {
    std::env::var_os("HOME")
}
"#;
    assert_eq!(problems(source), Vec::<String>::new());
}

#[test]
fn a_module_level_attribute_is_read() {
    let found = problems(
        r#"
#![expect(clippy::disallowed_methods, reason = "this module owns the runs")]

fn build() {
    let child = Command::new("cargo").spawn();
}
"#,
    );

    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].starts_with("src/main.rs:2: "), "{found:?}");
}

#[test]
fn a_child_type_under_an_unmarked_disallowed_types_attribute_fails() {
    let found = problems(
        r#"
#[expect(clippy::disallowed_types, reason = "the wait reaps the child")]
impl Reap for Child {
    fn kill(&mut self) {}
}
"#,
    );

    assert_eq!(found.len(), 1, "{found:?}");
}

#[test]
fn run_options_with_no_deadline_fail_with_their_file_and_line() {
    for build in ["RunOptions::new()", "RunOptions::default()"] {
        let source = format!(
            r"
fn build(command: Command) {{
    let options = {build};
    run(command, &options);
}}
"
        );
        let found = problems(&source);
        assert_eq!(found.len(), 1, "{build}: {found:?}");
        assert!(found[0].starts_with("src/main.rs:3: "), "{found:?}");
        assert!(found[0].contains("`// no limit: <why>`"), "{found:?}");
    }
}

#[test]
fn run_options_with_a_deadline_pass() {
    let source = r"
impl Builder {
    fn build(&self, command: Command) {
        let options = crumbkit_process::RunOptions::new().deadline(self.until);
        run(command, &options);
    }
}
";
    assert_eq!(problems(source), Vec::<String>::new());
}

#[test]
fn a_no_limit_comment_directly_above_the_statement_passes() {
    let source = r"
fn trust(command: Command) {
    // no limit: caddy trust waits for the person at the terminal to type a
    // password.
    let options = RunOptions::new();
    run(command, &options);
}
";
    assert_eq!(problems(source), Vec::<String>::new());
}

#[test]
fn a_no_limit_comment_two_statements_away_fails() {
    let source = r#"
fn trust(command: Command) {
    // no limit: caddy trust waits for the person at the terminal.
    let name = "caddy";
    let options = RunOptions::new();
    run(command, &options);
}
"#;
    assert_eq!(problems(source).len(), 1);
}

#[test]
fn a_cancel_alone_does_not_count_as_a_deadline() {
    let source = r"
fn follow(command: Command, cancel: Cancel) {
    let options = RunOptions::new().cancel(cancel);
    run(command, &options);
}
";
    assert_eq!(problems(source).len(), 1);
}

#[test]
fn run_options_inside_a_closure_are_read() {
    let source = r"
fn each(commands: Vec<Command>) {
    commands.into_iter().for_each(|command| {
        run(command, &RunOptions::new());
    });
}
";
    assert_eq!(problems(source).len(), 1);
}

#[test]
fn a_function_inside_a_body_is_read_as_a_body_of_its_own() {
    let source = r"
fn outer(command: Command) {
    fn inner(command: Command) {
        run(command, &RunOptions::new());
    }
    let until = Instant::now();
    run(command, &RunOptions::new().deadline(until));
}
";
    let found = problems(source);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].starts_with("src/main.rs:4: "), "{found:?}");
}

/// Writes each `(path, source)` of `files` below a new `src` folder, and
/// returns the problems of the package, with the temporary folder that holds
/// it.
fn package(label: &str, files: &[(&str, &str)]) -> (TempDir, Vec<String>) {
    let root = TempDir::new(label).unwrap();
    for (path, source) in files {
        let path = format!("src/{path}");
        if let Some((folder, _)) = path.rsplit_once('/') {
            root.create_dir(folder).unwrap();
        }
        root.write(&path, source);
    }
    let found = package_problems(&root.path().join("src"));
    (root, found)
}

/// A start in its own file, which an attribute in another file covers.
const GIT: &str = r#"
pub fn status() {
    let status = Command::new("git").status();
}
"#;

#[test]
fn an_unmarked_attribute_on_an_outline_module_fails_for_a_start_in_its_file() {
    let (_root, found) = package(
        "outline-module",
        &[
            (
                "main.rs",
                r#"
#[expect(clippy::disallowed_methods, reason = "git owns its runs")]
mod git;
"#,
            ),
            ("git.rs", GIT),
        ],
    );

    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains(&in_src("main.rs:2: ")), "{found:?}");
}

#[test]
fn an_unmarked_crate_root_attribute_fails_for_a_start_in_another_file() {
    let (_root, found) = package(
        "crate-root",
        &[
            (
                "lib.rs",
                r#"
#![allow(clippy::disallowed_methods, reason = "the tool runs git")]

mod git;
"#,
            ),
            ("git/mod.rs", GIT),
        ],
    );

    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains(&in_src("lib.rs:2: ")), "{found:?}");
}

#[test]
fn an_outline_module_attribute_reaches_a_start_in_a_nested_module() {
    let (_root, found) = package(
        "nested-module",
        &[
            (
                "main.rs",
                r#"
#[expect(clippy::disallowed_methods, reason = "the store runs git")]
mod store;
"#,
            ),
            ("store.rs", "mod git;\n"),
            ("store/git.rs", GIT),
        ],
    );

    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains(&in_src("main.rs:2: ")), "{found:?}");
}

#[test]
fn a_marked_attribute_on_an_outline_module_or_the_crate_root_passes() {
    let (_root, found) = package(
        "marked-outline",
        &[
            (
                "lib.rs",
                r#"
#![expect(clippy::disallowed_methods, reason = "own limit: git runs under a minute's deadline")]

#[expect(clippy::disallowed_methods, reason = "no limit: the service runs until the tool ends")]
mod git;
"#,
            ),
            ("git.rs", GIT),
        ],
    );

    assert_eq!(found, Vec::<String>::new());
}

#[test]
fn an_outline_module_attribute_for_another_effect_is_ignored() {
    let (_root, found) = package(
        "other-effect",
        &[
            (
                "main.rs",
                r#"
#[expect(clippy::disallowed_methods, reason = "the module reads the environment")]
mod home;
"#,
            ),
            (
                "home.rs",
                r#"
pub fn home() -> Option<OsString> {
    std::env::var_os("HOME")
}
"#,
            ),
        ],
    );

    assert_eq!(found, Vec::<String>::new());
}

#[test]
fn an_outline_module_whose_file_is_missing_counts_as_a_start() {
    let (_root, found) = package(
        "missing-module",
        &[(
            "main.rs",
            r#"
#[expect(clippy::disallowed_methods, reason = "git owns its runs")]
mod git;
"#,
        )],
    );

    assert_eq!(found.len(), 1, "{found:?}");
}

#[test]
fn an_outline_module_with_a_path_attribute_counts_as_a_start() {
    let (_root, found) = package(
        "path-module",
        &[
            (
                "main.rs",
                r#"
#[expect(clippy::disallowed_methods, reason = "the module reads the environment")]
#[path = "home.rs"]
mod place;
"#,
            ),
            ("home.rs", "pub fn home() {}\n"),
        ],
    );

    assert_eq!(found.len(), 1, "{found:?}");
}

#[test]
fn crumbkits_own_packages_meet_the_rule() {
    // crumbkit-process and crumbkit-child implement the starts that the
    // rule sends every other package to, so the check leaves them out.
    let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut names: Vec<_> = std::fs::read_dir(&crates)
        .unwrap()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name != "crumbkit-process" && name != "crumbkit-child")
        .collect();
    names.sort();
    for name in names {
        super::check_process_starts(crates.join(name));
    }
}
