//! The one-screen check, which fails a command whose default text is longer
//! than one screen of 24 rows of 80 columns, and a list that leaves rows
//! out without saying so (ADR-0310).

use std::path::Path;
use std::time::Duration;

use clap::Command;
use crumbkit::help::LeafDocument;
use crumbkit::{Shape, Tool};

use crate::allow::{Allow, Allowances, Rule};
use crate::examples::{Examples, example_golden_name, read_stdin, setup_problem};
use crate::help::command_line;
use crate::runs::{self, Place, TIMEOUT, WorkDir, Xdg};
use crate::tree;

mod count;
#[cfg(test)]
mod tests;

use count::{is_count_line, rows};

/// The rows of one screen that a command's output may use: 24 rows, less
/// the typed command line and the next prompt.
const SCREEN_ROWS: usize = 22;

/// The flags that ask for output in full, whose examples the check does not
/// measure (ADR-0138, ADR-0140).
const FULL_FORM: &[&str] = &[
    "--all",
    "--long",
    "--verbose",
    "--fields",
    "--json",
    "--follow",
    "--help",
];

/// The ends of the paths of crumbkit's own commands that print a document
/// that the caller named, which the check never measures.
const DOCUMENTS: &[&[&str]] = &[
    &["schemas", "show"],
    &["skills", "print"],
    &["completion", "print"],
];

/// The ends of the paths of crumbkit's own commands that report what they
/// did or found, in one row for each shell or for each skill and
/// skills folder. The tool's own shells and skills bound those rows, so the
/// check does not ask these commands for `Page`, and it still measures
/// their examples (ADR-0311).
const REPORTS: &[&[&str]] = &[
    &["skills", "install"],
    &["skills", "check"],
    &["completion", "install"],
    &["completion", "check"],
];

/// The problem of a leaf whose document is a list of rows.
const LIST: &str =
    "prints a list, which cannot report its total; return a Listing and flatten crumbkit's Page";

/// The problem of a listing whose command lacks crumbkit's `Page`.
const NO_PAGE: &str = "prints a listing without crumbkit's Page flags `--limit` and `--all`";

/// Checks that each command of `tool` prints at most one screen by default
/// and that each list says what it leaves out, and panics, as a failed test
/// assertion does, naming every command that does not.
///
/// One screen is 24 rows of 80 columns, of which a command may use 22,
/// because the typed command line and the next prompt take two. Each line
/// of standard output and standard error counts its characters, without
/// colour codes, divided by 80 and rounded up, and at least one row.
///
/// The check does three things:
///
/// - It runs each example of the tool record whose words hold none of
///   `--all`, `--long`, `--verbose`, `--fields`, `--json`, `--follow` and
///   `--help`, and fails a run that prints more than 22 rows, a failed run
///   and a `-h` page included.
/// - It fails a leaf whose document is a list of rows
///   ([`Shape::List`]), which cannot report its total, and a leaf whose
///   document is a [`Shape::Listing`] and whose command lacks crumbkit's
///   `Page` flags `--limit` and `--all`.
/// - For each listing leaf that takes `Page`, it runs each example that
///   does not ask for the full form with `--json --limit 1`, and, for
///   each run whose document leaves rows out, runs the example with
///   `--limit 1` and requires that
///   the first line on standard error is the count line, such as
///   ``1 of 6 books; `shelf books list --all` prints every one``. A listing
///   leaf none of whose run examples leaves rows out fails, because the
///   check cannot see its count line, unless opt-outs skip every one of its
///   examples, as the paragraphs below describe.
///
/// An [`Allow`] from [`Rule::OneScreen`] in `allow` excuses the command it
/// names and every command below it. A command takes one when its rows
/// are bounded some other way: it prints a document that the caller
/// names, it is a full-screen view, or it reports on what the caller
/// named, so the caller's words bound its rows. An opt-out that names no
/// command or excuses nothing fails.
///
/// crumbkit's own commands that print a document the caller named,
/// `schemas show`, `skills print` and `completion print`, are never
/// measured. crumbkit's own `skills install`, `skills check`,
/// `completion install` and `completion check` need no `Page` and no
/// opt-out, because each reports what it did or found in one row for each
/// shell or for each skill and skills folder, and the tool's own shells
/// and skills bound those rows. The check still fails their examples that
/// print more than 22 rows. The check knows each of these commands by the
/// end of its path and by its document being one of crumbkit's own, so a
/// tool's own command at the same path gets no excuse, and crumbkit's
/// command mounted below another name, such as `crumbkit skills install`,
/// keeps it.
///
/// The check skips the examples that `examples` skips through
/// [`Rule::Examples`] and [`Allow::example`](crate::Allow::example), and
/// each example that needs a precondition that
/// [`Examples::provides`](crate::Examples::provides) does not list. The
/// list and `Page` checks still run on a command whose examples it skips.
/// When those opt-outs skip every example of a listing, the check does not
/// ask it for the count line, because no example runs that could show it.
/// A listing with no examples, or whose examples ask for the full form or
/// need a precondition that is not provided, is still asked for it.
///
/// ```no_run
/// use clap::Command;
/// use crumbkit::Tool;
/// use crumbkit_test::{Allow, Examples, Rule};
///
/// const ALLOW: &[Allow] =
///     &[Allow::new(Rule::OneScreen, "top", "A full-screen view redraws to the terminal's size.")];
/// // In an integration test, the binary is `env!("CARGO_BIN_EXE_shelf")`.
/// const EXAMPLES: Examples<'_> = Examples::new("/path/to/shelf", "tests/golden/examples");
///
/// let shelf = Command::new("shelf").subcommand(Command::new("top"));
///
/// crumbkit_test::check_screen(&shelf, &Tool::new(), &EXAMPLES, ALLOW);
/// ```
///
/// # Panics
///
/// Panics when a command breaks a rule above, when a run cannot start, or
/// when the check cannot create a run's XDG directories. The message lists
/// each problem on its own line under the line `these commands print more
/// than one screen or leave rows out unsaid:`.
pub fn check_screen(command: &Command, tool: &Tool, examples: &Examples<'_>, allow: &[Allow]) {
    let expanded = tree::expanded(command);
    let command = &*expanded;
    let mut allowances = Allowances::new(allow, &[Rule::OneScreen]);
    let problems = check(command, tool, examples, &mut allowances, TIMEOUT);
    allowances.report(
        command,
        "these commands print more than one screen or leave rows out unsaid",
        problems,
    );
}

/// Runs [`check_screen`] with `timeout` for each run, and returns its
/// problems.
fn check(
    command: &Command,
    tool: &Tool,
    examples: &Examples<'_>,
    allowances: &mut Allowances<'_>,
    timeout: Duration,
) -> Vec<String> {
    if let Some(problem) = setup_problem(examples) {
        return vec![problem];
    }
    let mut skips = Allowances::new(examples.opt_outs(), &[Rule::Examples]);
    let visits = tree::walk(command);
    let mut problems = Vec::new();
    for leaf in tool.get_help().get_leaves() {
        let path = leaf.path();
        let below = path.join(" ");
        let Some(visit) = visits.iter().find(|visit| visit.below() == below) else {
            continue;
        };
        let built_in = leaf
            .get_document()
            .is_some_and(|document| document.document().is_built_in());
        let crumbkits = |paths: &[&[&str]]| built_in && paths.iter().any(|end| path.ends_with(end));
        if crumbkits(DOCUMENTS) {
            continue;
        }
        let skipped = skips.excuses(Rule::Examples, &below);
        let called = crate::allow::command_line(command, &below);
        let shape = leaf.get_document().and_then(LeafDocument::shape);
        let mut found = Vec::new();
        let counted = shape == Some(Shape::Listing) && pages(visit.command());
        match shape {
            Some(Shape::List) => found.push(format!("{called}: {LIST}")),
            Some(Shape::Listing) if !pages(visit.command()) && !crumbkits(REPORTS) => {
                found.push(format!("{called}: {NO_PAGE}"));
            }
            _ => {}
        }
        let mut leaves_out = false;
        let mut opted_out = 0;
        for example in leaf.get_examples() {
            let words = example.words();
            let line = command_line(&called, words);
            if skipped || skips.excuses_example(&below, words) {
                opted_out += 1;
                continue;
            }
            if !examples.missing(example.get_needs()).is_empty()
                || words.iter().any(|word| full_form(word))
            {
                continue;
            }
            let stdin = match read_stdin(Path::new(examples.goldens()), &example_golden_name(&line))
            {
                Ok(stdin) => stdin,
                Err(problem) => {
                    problems.push(format!("{line}: {problem}"));
                    continue;
                }
            };
            let args: Vec<&str> = path.iter().chain(words).copied().collect();
            let ran = match run(examples, &args, stdin.as_deref(), timeout) {
                Ok(ran) => ran,
                Err(problem) => {
                    problems.push(format!("{line}: {problem}"));
                    continue;
                }
            };
            let printed = rows(&ran.0) + rows(&ran.1);
            if printed > SCREEN_ROWS {
                found.push(format!(
                    "{line}: prints {printed} rows, and one screen holds {SCREEN_ROWS} rows of 80 columns"
                ));
            }
            if counted && let Ok(problem) = count_line(examples, &args, stdin.as_deref(), timeout) {
                leaves_out = true;
                found.extend(problem.map(|problem| format!("{line}: {problem}")));
            }
        }
        let every_example_opted_out =
            !leaf.get_examples().is_empty() && opted_out == leaf.get_examples().len();
        if counted && !leaves_out && !every_example_opted_out {
            found.push(format!(
                "{called}: no example that the check runs leaves rows out with `--limit 1`, so the check cannot read its count line; add an example that types neither `--limit` nor a full-form flag, needs no precondition that the suite lacks, and whose fixture holds at least 2 rows"
            ));
        }
        if !found.is_empty() && !allowances.excuses(Rule::OneScreen, &below) {
            problems.extend(found);
        }
    }
    problems
}

/// Reports whether `command` takes crumbkit's `Page` flags: `--limit`,
/// which takes a value, and `--all`.
fn pages(command: &Command) -> bool {
    let long = |name: &str| {
        command
            .get_arguments()
            .find(|arg| arg.get_long() == Some(name))
    };
    long("limit").is_some_and(tree::takes_values) && long("all").is_some()
}

/// Reports whether `word` asks for the full form, as `--fields=name` does.
fn full_form(word: &str) -> bool {
    let flag = word.split_once('=').map_or(word, |(flag, _)| flag);
    FULL_FORM.contains(&flag)
}

/// The mark of a run of an example whose document leaves no rows out with
/// `--limit 1`, or that did not run to its end, so it shows no count line.
struct Skipped;

/// Runs `args` with `--json --limit 1`, and, when the document leaves rows
/// out, with `--limit 1`, and returns the problem of its count line, or
/// `None` when its first line on standard error is one.
fn count_line(
    examples: &Examples<'_>,
    args: &[&str],
    stdin: Option<&[u8]>,
    timeout: Duration,
) -> Result<Option<String>, Skipped> {
    let limited: Vec<&str> = args.iter().copied().chain(["--limit", "1"]).collect();
    let mut json = limited.clone();
    json.push("--json");
    let (stdout, _) = run(examples, &json, stdin, timeout).map_err(|_| Skipped)?;
    let truncated = runs::documents(&stdout)
        .first()
        .is_some_and(|document| document["truncated"] == true);
    if !truncated {
        return Err(Skipped);
    }
    let (_, stderr) = run(examples, &limited, stdin, timeout).map_err(|_| Skipped)?;
    let first = stderr.lines().next().unwrap_or_default();
    Ok((!is_count_line(first)).then(|| {
        format!(
            "with `--limit 1`, the first line on standard error is not the count line, such as ``1 of 6 books; `shelf books list --all` prints every one``: {first:?}"
        )
    }))
}

/// Runs the binary of `examples` once with `args` and `stdin` in fresh XDG
/// directories, in the working directory of `examples` or a new copy of its
/// fresh fixture, and returns its standard output and standard error.
fn run(
    examples: &Examples<'_>,
    args: &[&str],
    stdin: Option<&[u8]>,
    timeout: Duration,
) -> Result<(String, String), String> {
    let xdg = Xdg::new("screen", examples.xdg_fixture())?;
    let work = WorkDir::new("screen-dir", examples.working_dir())?;
    let place = Place {
        dir: work.path(),
        stdin,
        env: &[],
    };
    match runs::run(
        examples.binary(),
        examples.variables(),
        &xdg,
        args,
        place,
        timeout,
    )? {
        runs::Ran::Exited(output) => Ok((
            String::from_utf8_lossy(&output.stdout).into_owned(),
            String::from_utf8_lossy(&output.stderr).into_owned(),
        )),
        runs::Ran::Stopped => Err(runs::stopped(timeout)),
    }
}
