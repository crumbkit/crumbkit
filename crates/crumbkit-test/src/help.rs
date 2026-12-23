//! The tool record check, which keeps a tool's goal headings, leaves and help
//! topics in step with its command tree.

use clap::parser::ValueSource;
use clap::{ArgMatches, Command, FromArgMatches as _};
use crumbkit::help::{Column, Leaf, LeafDocument, ViewFlag, quote};
use crumbkit::{Shape, Tool, ViewFlags};

use crate::allow::{Allow, Allowances, Rule};
use crate::tree::{self, DASHED_NAME, is_dashed};

mod children;
mod document;
mod guide;
mod notes;
#[cfg(test)]
mod tests;

/// Checks that `tool` names the commands of the tree of `command` as
/// crumbkit's goal headings list them and as its leaves describe them, and
/// panics, as a failed test assertion does, naming every problem it finds.
///
/// `crumbkit::parse` and `crumbkit::help::extend` never fail on a tool record
/// at runtime: they skip a group, a leaf or a name that matches no command, and
/// list a visible subcommand that no goal names under a final `Commands`
/// heading. This check catches each of those cases in a test instead. A group's
/// path runs from `command`, and the check reads the tree as the tool built it,
/// so clap's generated `help` subcommand is never a child. It finds:
///
/// - a root, set with `Help::root`, whose path names no command, matching
///   real names only, because `parse` then answers topics at the clap root;
/// - a group whose path names no command, matching real names only;
/// - a group whose path names a command without subcommands;
/// - a goal that names a command that is not a subcommand of its group,
///   such as an alias or a misspelt name;
/// - a visible subcommand of a group that no goal names;
/// - a subcommand that two goals of its group name, or that one goal names
///   twice;
/// - two groups with one path, because each group replaces the goal
///   headings of the one before it, so help shows only the last;
/// - a leaf whose path names no command, matching real names only;
/// - a leaf whose path names a command with subcommands;
/// - two leaves with one path, because `parse` applies only the first;
/// - an example that clap refuses when it parses the tool's name, the
///   leaf's path and the example's words, naming clap's error kind and the
///   example's command line as help prints it, with each word that a POSIX
///   shell would split or expand between single quotes. An
///   example with `--help` or `--version` counts as refused, because an
///   example shows a real run. The check parses every example, including
///   one that needs a precondition that a test run may not provide
///   (`Example::needs`);
/// - an example whose view flags `parse` refuses, by the rule that
///   `parse` applies (`Leaf::view_refusal_message`): a flag that the leaf
///   does not offer (`Leaf::offers`), `--fields` without `--json` on a
///   headed document, or two flags that cannot work together, such as
///   `--fields` with `--long`. The problem quotes crumbkit's refusal. An
///   example also fails when it types `--long` or `--full` where the flag
///   adds nothing to the JSON, offered or not, because crumbkit prints a
///   note that says so;
/// - a visible command without subcommands, the root included when it has
///   none, that no leaf with at least one example names, because its help
///   then shows no example, unless an opt-out from [`Rule::HelpExamples`]
///   in `allow` covers it;
/// - a leaf whose [`Effects`](crumbkit::help::Effects) change something,
///   whose command takes a view flag and that declares no document with
///   `Leaf::document` or `Leaf::stream`, because the leaf then offers
///   every view flag, and only `finish` or `stream` refuses a flag that
///   the output cannot use, after the handler has made its change
///   (ADR-0016), unless an opt-out from [`Rule::HelpDocument`] in `allow`
///   covers it. A command takes a view flag when it declares an argument
///   with one of the ids of [`ViewFlags`], such as `ViewFlags::JSON_ID`,
///   or reaches one that a command above it declares global, which is how
///   `parse` recognises one (ADR-0115, ADR-0208). A read-only leaf, a leaf
///   without effects and a leaf whose command takes no view flag pass
///   without a document. So does a leaf that passes on a program's exit code
///   (`Leaf::passes_on_exit`), because `crumbkit_child::hand_over` refuses
///   `--json` and `--fields` before the program starts, and a leaf that
///   prints no result (`Leaf::prints_no_result`), because it offers no
///   view flag (ADR-0143);
/// - a leaf that declares a document and also that its command prints no
///   result, because help and `parse` then follow the document and ignore
///   the declaration;
/// - a leaf's [`Choices`](crumbkit::pick::Choices) whose argument id names
///   no argument of the leaf's command, because a picker then never offers
///   them;
/// - a leaf note (`Leaf::notes`) that is empty or holds a line break,
///   because help prints each note on one indented line;
/// - a leaf column whose name is not a field of the leaf's row type, such
///   as a misspelt name in `Row::COLUMNS` or `Row::LONG_COLUMNS`, because
///   no row has a value for it and the table leaves it out;
/// - a headed leaf (`Document::headed`) whose row type has a field with
///   both a `text` and a `base64` property, because its JSON then holds the
///   bytes under that field; the row marks its `Bytes` field
///   `#[serde(flatten)]` (ADR-0062);
/// - a headed leaf whose row type has fields but no top-level `text` and
///   `base64`, such as one with no `Bytes` field;
/// - a leaf whose document holds rows and is not headed, and whose row
///   type has no `Row::COLUMNS`, because its table and its JSON without
///   `--full` then print nothing of each row. `finish` and `stream` already
///   fail to compile for such a row type in every result but a batch
///   (ADR-0063). A row type that sets `Row::WHOLE` and names no columns in
///   either list is exempt, because its text prints each row as one line
///   of JSON and its JSON holds every field;
/// - a leaf whose row type sets `Row::WHOLE`, names no columns in either
///   list and has fields in its JSON Schema, because those fields could be
///   the columns of a table (ADR-0065);
/// - a leaf whose row type's `Row::LINE` is not one non-empty line,
///   because help shows the form on one line, and a headed leaf whose row
///   type sets `Row::LINE`, because a headed batch's text prints each row's
///   bytes and never the line (ADR-0064);
/// - a leaf whose row type's `Row::CHILDREN` names a field that is not a
///   field of the row type, has no doc comment, or is also one of its
///   `Row::COLUMNS` or `Row::LONG_COLUMNS`, and a headed leaf whose row
///   type sets `Row::CHILDREN`, because a headed batch's text never prints
///   the child lines (ADR-0120);
/// - a leaf whose row type's `Children::help` is empty, holds a control
///   character or does not end with a full stop, because help prints it as
///   one sentence on one line (ADR-0137);
/// - a name in a leaf's `Row::UNCUT_COLUMNS` that is in neither
///   `Row::COLUMNS` nor `Row::LONG_COLUMNS`, because it then keeps no
///   column of the table whole when the table fits a terminal (ADR-0121);
/// - a leaf column without a description, naming the field whose doc
///   comment is missing, because `--help` lists the column without one;
/// - a leaf whose row type's `Row::PROBLEM` names a column, with
///   `Problem::field` or `Problem::by`, that is not one of its
///   `Row::COLUMNS`, because the compact table then hides the problem that
///   makes the run exit with 1;
/// - a leaf whose `Problem::field` field's type is not a string, a boolean or a
///   value that can be null, because no value of it then means that the
///   row has no problem;
/// - a leaf whose row type's `Row::WARNING` breaks the same two rules as its
///   `Row::PROBLEM`, with `Warning::field` or `Warning::by`, and a leaf
///   whose `Warning::field` names the field of its `Problem::field`, because
///   a row that reports both counts only as a problem;
/// - a topic whose name is the name or an alias of a command directly under
///   `command`, because `<tool> help <name>` prints that command's help;
/// - a topic whose text is empty or only whitespace;
/// - a topic whose name an earlier topic already has, because `parse`
///   prints only the first;
/// - a topic name that is not lowercase ASCII letters and digits in words
///   joined by single dashes, starting with a letter, such as `catalogue`.
///
/// A hidden subcommand passes whether or not a goal names it, and a hidden
/// command needs no leaf. A command that no group names keeps clap's list
/// and is not checked. The column rules read
/// [`LeafDocument::column_descriptions`](crumbkit::help::LeafDocument::column_descriptions),
/// the data that the leaf's `--help` lists. A topic with
/// an empty summary passes.
///
/// Two rules take an opt-out, an [`Allow`] with a stated reason, which
/// covers the command it names and every command below it
/// ([opt-outs docs]):
///
/// - [`Rule::HelpExamples`] excuses the example rule, so a tool that
///   adopts goal headings and leaves before it has written an example for
///   every command passes the check, and the reason says when the examples
///   come;
/// - [`Rule::HelpDocument`] excuses the document rule, so a tool that
///   prints its own output and uses crumbkit for help can declare the
///   effects of a leaf that changes something before its output moves
///   onto crumbkit's documents. crumbkit then cannot refuse a view flag
///   that the output cannot use before the change happens, so the tool's
///   own output decides what the flag does.
///
/// The check fails on such an opt-out that names no command or excuses no
/// problem, so the opt-out goes once the command has an example or a
/// document. The other rules take no opt-out, because a tool that wants
/// clap's list for a command leaves that command out of the tool record, and
/// each other problem is a name or a declaration that the tool can
/// correct. The check reads only the opt-outs of its own rules, so a tool
/// passes the one list that it passes to every check.
///
/// ```
/// use clap::Command;
/// use crumbkit::Tool;
/// use crumbkit::help::{Example, Goal, Group, Help, Leaf, Topic};
///
/// const TOOL: Tool = Tool::new().help(
///     Help::new()
///         .groups(&[Group::new(
///             &["books"],
///             &[Goal::new("Read", &["list", "show"])],
///         )])
///         .leaves(&[
///             Leaf::new(&["books", "list"]).examples(&[Example::new(&[], "Print the books")]),
///             Leaf::new(&["books", "show"])
///                 .examples(&[Example::new(&[], "Show the first book")]),
///         ])
///         .topics(&[Topic::new(
///             "catalogue",
///             "Where the books come from",
///             "The catalogue is built into the binary.\n",
///         )]),
/// );
///
/// let shelf = Command::new("shelf").subcommand(
///     Command::new("books")
///         .subcommand(Command::new("list"))
///         .subcommand(Command::new("show")),
/// );
///
/// crumbkit_test::check_help(&shelf, &TOOL, &[]);
/// ```
///
/// # Panics
///
/// Panics when the tool record breaks a rule above, or when an opt-out from
/// [`Rule::HelpExamples`] or [`Rule::HelpDocument`] names no command or
/// excuses no problem. The
/// message lists each problem on its own line and names each command by its
/// path from `command`, such as `shelf books`.
///
/// [opt-outs docs]: https://github.com/crumbkit/crumbkit/blob/main/docs/behaviour/adoption/opt-outs.md
pub fn check_help(command: &Command, tool: &Tool, allow: &[Allow]) {
    let expanded = tree::expanded(command);
    let command = &*expanded;
    let mut allowances = Allowances::new(allow, &[Rule::HelpExamples, Rule::HelpDocument]);
    let mut problems = Vec::new();
    let root = tool.get_help().get_root();
    if tree::find(command, root.iter().copied()).is_none() {
        problems.push(format!("the root `{}` names no command", root.join(" ")));
    }
    let groups = tool.get_help().get_groups();
    for (index, group) in groups.iter().enumerate() {
        let path = group.path();
        let Some(node) = tree::find(command, path.iter().copied()) else {
            problems.push(format!("the group `{}` names no command", path.join(" ")));
            continue;
        };
        let text = std::iter::once(command.get_name())
            .chain(path.iter().copied())
            .collect::<Vec<_>>()
            .join(" ");
        if !node.has_subcommands() {
            problems.push(format!(
                "{text}: the tool record gives the command goals, and it has no subcommands to list under them"
            ));
            continue;
        }
        // Only the second group with a path reports it, so a path that
        // three groups share is one problem.
        let earlier = groups[..index]
            .iter()
            .filter(|earlier| earlier.path() == path)
            .count();
        if earlier == 1 {
            problems.push(format!(
                "{text}: two groups name the command, and help shows only the goals of the last"
            ));
        }
        for goal in group.goals() {
            for &name in goal.commands() {
                if tree::find(node, [name]).is_none() {
                    problems.push(format!(
                        "{text}: the goal `{}` names `{name}`, which is not a subcommand of the command",
                        goal.heading()
                    ));
                }
            }
        }
        for subcommand in node.get_subcommands() {
            let name = subcommand.get_name();
            let mut headings: Vec<String> = Vec::new();
            for goal in group.goals() {
                let times = goal
                    .commands()
                    .iter()
                    .filter(|&&named| named == name)
                    .count();
                if times > 0 {
                    headings.push(format!("`{}`", goal.heading()));
                }
                if times > 1 {
                    problems.push(format!(
                        "{text}: the goal `{}` names `{name}` more than once, so help lists it more than once under that heading",
                        goal.heading()
                    ));
                }
            }
            match headings.as_slice() {
                [] if !subcommand.is_hide_set() => problems.push(format!(
                    "{text}: no goal names the visible subcommand `{name}`, so help lists it under a final `Commands` heading"
                )),
                [] | [_] => {}
                [first @ .., last] => problems.push(format!(
                    "{text}: the goals {} and {last} name `{name}`, so help lists it under each of them",
                    first.join(", ")
                )),
            }
        }
    }
    check_leaves(command, tool, &mut allowances, &mut problems);
    check_topics(command, tool, &mut problems);
    allowances.report(command, "help rules", problems);
}

/// Adds a problem to `problems` for each leaf of `tool` that breaks a leaf
/// rule of [`check_help`], and for each visible command without
/// subcommands that no leaf with an example names and no opt-out in
/// `allowances` covers.
fn check_leaves(
    command: &Command,
    tool: &Tool,
    allowances: &mut Allowances<'_>,
    problems: &mut Vec<String>,
) {
    let tool_name = command.get_name();
    let leaves = tool.get_help().get_leaves();
    // clap builds the tree that it parses, so the examples parse against a
    // copy, and `command` stays as the tool built it for the other rules.
    let mut parser = command.clone();
    for (index, leaf) in leaves.iter().enumerate() {
        let path = leaf.path();
        let Some(node) = tree::find(command, path.iter().copied()) else {
            problems.push(format!("the leaf `{}` names no command", path.join(" ")));
            continue;
        };
        let text = std::iter::once(tool_name)
            .chain(path.iter().copied())
            .collect::<Vec<_>>()
            .join(" ");
        if node.has_subcommands() {
            problems.push(format!(
                "{text}: the tool record declares the command a leaf, and it has subcommands"
            ));
            continue;
        }
        // Only the second leaf with a path reports it, so a path that three
        // leaves share is one problem.
        let earlier = leaves[..index]
            .iter()
            .filter(|earlier| earlier.path() == path)
            .count();
        if earlier == 1 {
            problems.push(format!(
                "{text}: two leaves name the command, and help shows only the first"
            ));
        }
        for example in leaf.get_examples() {
            let args = std::iter::once(tool_name)
                .chain(path.iter().copied())
                .chain(example.words().iter().copied());
            let line = command_line(&text, example.words());
            match parser.try_get_matches_from_mut(args) {
                Ok(matches) => {
                    push_view_flag_problems(&text, "example", &line, leaf, &matches, problems);
                }
                Err(error) => problems.push(format!(
                    "{text}: clap refuses the example `{line}` with the error kind {:?}",
                    error.kind()
                )),
            }
        }
        document::check_document(&text, leaf, command, allowances, problems);
        for choices in leaf.get_choices() {
            let id = choices.arg();
            if !node.get_arguments().any(|arg| arg.get_id() == id) {
                problems.push(format!(
                    "{text}: the choices for `{id}` name no argument of the command, so a picker never offers them"
                ));
            }
        }
        check_columns(&text, leaf, problems);
        check_line(&text, leaf, problems);
        children::check_children(&text, leaf, problems);
        notes::check_notes(&text, leaf, problems);
        check_uncut(&text, leaf, problems);
    }
    for visit in tree::walk_visible(command) {
        let named = leaves
            .iter()
            .any(|leaf| !leaf.get_examples().is_empty() && leaf.path().join(" ") == visit.below());
        if !visit.command().has_subcommands()
            && !named
            && !allowances.excuses(Rule::HelpExamples, visit.below())
        {
            problems.push(format!(
                "{}: no leaf with an example names the command, so its help shows no example",
                visit.path()
            ));
        }
    }
}

/// Adds a problem to `problems` for each column of the leaf at `text` that
/// is not a field of its row type or has no description, for the problem
/// column that `check_problem` refuses, for a headed leaf's `Bytes` field
/// that is not flattened, and for rows
/// whose row type has no compact column.
fn check_columns(text: &str, leaf: &Leaf, problems: &mut Vec<String>) {
    let Some(document) = leaf.get_document() else {
        return;
    };
    let columns = document.column_descriptions();
    if let Some(column) = document.problem_column() {
        check_mark(
            text,
            Mark::Problem,
            column,
            document.problem().is_some(),
            &columns,
            problems,
        );
    }
    if let Some(column) = document.warning_column() {
        check_mark(
            text,
            Mark::Warning,
            column,
            document.warning().is_some(),
            &columns,
            problems,
        );
        if document.warning().is_some() && document.warning() == document.problem() {
            problems.push(format!(
                "{text}: the warning field `{column}` is also the problem field, so every row that reports a warning reports a problem and no row counts as a warning; name another field in `Warning::field`"
            ));
        }
    }
    if let Some(name) = document.unflattened_bytes_field() {
        problems.push(format!(
            "{text}: the field `{name}` holds the bytes as `text` and `base64` beside the row's other fields, so the JSON of the headed document does not hold them at the top level; mark the `Bytes` field `#[serde(flatten)]`"
        ));
    } else if document.headed_row_lacks_bytes_fields() {
        problems.push(format!(
            "{text}: the row type has fields but no top-level `text` and `base64`, so the JSON of the headed document does not hold the bytes; add a `Bytes` field marked `#[serde(flatten)]`"
        ));
    }
    let headed = document.document().is_headed();
    // Prose and bytes have no rows, a headed batch prints each row's bytes
    // in text and every field in JSON, and rows that print whole without
    // columns print each row's own line in text and every field in JSON,
    // so only other rows need a compact column. The compiler refuses a
    // whole row type without columns and without a `LINE` for every shape
    // but a batch, which this check covers (ADR-0072).
    let without_rows = matches!(document.shape(), Some(Shape::Prose | Shape::Bytes));
    let rows = !without_rows && !headed;
    let whole_without_columns = document.rows_whole() && columns.is_empty();
    if rows && whole_without_columns && document.line().is_none() {
        problems.push(format!(
            "{text}: the row type sets Row::WHOLE and has no COLUMNS and no LINE, so its text has no form for a row; declare the row's own text line in `Row::LINE`"
        ));
    } else if rows && whole_without_columns && document.row_has_fields() {
        problems.push(format!(
            "{text}: the row type has fields and no COLUMNS, so its text prints each row's own line where a table could show its fields; name the fields that identify a row in `Row::COLUMNS`"
        ));
    } else if rows && !whole_without_columns && columns.iter().all(Column::is_long) {
        problems.push(format!(
            "{text}: the row type has no COLUMNS, so the table and the JSON without --full print nothing of each row; name the fields that identify a row in `Row::COLUMNS`"
        ));
    }
    for column in columns {
        let name = column.name();
        if !column.is_property() {
            problems.push(format!(
                "{text}: the column `{name}` is not a field of the row type, so no row has a value for it and the table leaves it out"
            ));
        } else if column.description().is_none() {
            problems.push(format!(
                "{text}: the column `{name}` has no description, because the field `{name}` of the row type has no doc comment"
            ));
        }
    }
}

/// Adds a problem to `problems` when the leaf at `text` declares a text
/// line form, `Row::LINE`, that is not one non-empty line, or declares one
/// for a headed document, whose text never prints it (ADR-0064).
fn check_line(text: &str, leaf: &Leaf, problems: &mut Vec<String>) {
    let Some(line) = leaf.get_document().and_then(LeafDocument::line) else {
        return;
    };
    if line.trim().is_empty() || line.contains(['\n', '\r']) {
        problems.push(format!(
            "{text}: the row type's LINE is not one non-empty line, so help cannot show the form of each row's line on one line; write the form as one line, such as `<ID> <TITLE>`"
        ));
    }
    if leaf
        .get_document()
        .is_some_and(|document| document.document().is_headed())
    {
        problems.push(format!(
            "{text}: the row type declares LINE and the document is headed, so its text prints each row's bytes and never the line; remove LINE or the headed form"
        ));
    }
}

/// Adds a problem to `problems` for each name in the row type's
/// `Row::UNCUT_COLUMNS` of the leaf at `text` that is in neither
/// `Row::COLUMNS` nor `Row::LONG_COLUMNS`, because such a name keeps no
/// column of the table whole (ADR-0121).
fn check_uncut(text: &str, leaf: &Leaf, problems: &mut Vec<String>) {
    let Some(document) = leaf.get_document() else {
        return;
    };
    let columns = document.column_descriptions();
    for name in document.uncut_columns() {
        if !columns.iter().any(|column| column.name() == *name) {
            problems.push(format!(
                "{text}: the row type's UNCUT_COLUMNS names `{name}`, which is in neither COLUMNS nor LONG_COLUMNS, so the name keeps no column of the table whole; name a column from COLUMNS or LONG_COLUMNS, or remove the name"
            ));
        }
    }
}

/// What a column of a row type marks: a row that decides the exit, or a row
/// that deserves attention and leaves the exit alone.
#[derive(Clone, Copy)]
enum Mark {
    /// `Row::PROBLEM`.
    Problem,
    /// `Row::WARNING`.
    Warning,
}

impl Mark {
    /// Returns the word that names the mark in a message.
    const fn word(self) -> &'static str {
        match self {
            Self::Problem => "problem",
            Self::Warning => "warning",
        }
    }

    /// Returns what the compact table hides when it leaves the column out.
    const fn hides(self) -> &'static str {
        match self {
            Self::Problem => "the problem that decides the exit",
            Self::Warning => "the warning that the note counts",
        }
    }
}

/// Adds a problem to `problems` when `name`, the column that `Row::PROBLEM`
/// or `Row::WARNING` names for the leaf at `text`, is not one of `columns`
/// without `--long`. When the row type names the column with
/// `Problem::field` or `Warning::field`, so `field` is true, it also adds
/// one when the column's type has no value that means an unmarked row.
fn check_mark(
    text: &str,
    mark: Mark,
    name: &str,
    field: bool,
    columns: &[Column],
    problems: &mut Vec<String>,
) {
    let kind = if field { "field" } else { "column" };
    let word = mark.word();
    let column = columns
        .iter()
        .find(|column| column.name() == name && !column.is_long());
    match column {
        None => problems.push(format!(
            "{text}: the {word} {kind} `{name}` is not one of the row type's COLUMNS, so the compact table hides {}",
            mark.hides()
        )),
        Some(column) if field && column.is_property() && !column.can_be_empty() => problems.push(format!(
            "{text}: the {word} field `{name}` is not a string, a boolean or a value that can be null, so no value of it means that the row has no {word}"
        )),
        Some(_) => {}
    }
}

/// Adds a problem to `problems` when `parse` refuses the view flags that
/// the command line `line` of `leaf` types, and one for each typed view
/// flag that adds nothing to the leaf's JSON, as `LeafDocument::adds_nothing`
/// decides (ADR-0149). `matches` holds the matches of `line`. crumbkit
/// refuses the first kind and prints a note for the second, so an example
/// should type neither. A problem starts with `prefix` and names the line
/// as a `noun`, such as `example` or `command`.
///
/// The refusal comes from `Leaf::view_refusal_message`, the rule that
/// `parse` applies, so this check and `parse` judge every line alike.
pub(crate) fn push_view_flag_problems(
    prefix: &str,
    noun: &str,
    line: &str,
    leaf: &Leaf,
    matches: &ArgMatches,
    problems: &mut Vec<String>,
) {
    let (level, typed) = typed_view_flags(matches);
    let json = typed(ViewFlags::JSON_ID);
    // A tool that takes only some of the view flags, such as `--json`
    // alone, cannot build `ViewFlags` from its matches, which panics, and
    // it cannot type two flags that do not work together, so the check
    // builds them only when the matches know all four ids.
    let has_flags = [
        ViewFlags::JSON_ID,
        ViewFlags::FIELDS_ID,
        ViewFlags::LONG_ID,
        ViewFlags::FULL_ID,
    ]
    .into_iter()
    .all(|id| level.try_contains_id(id).is_ok());
    let flags = has_flags
        .then(|| ViewFlags::from_arg_matches(level).ok())
        .flatten();
    let refusal = leaf.view_refusal_message(flags, |flag| typed(flag.id()), json);
    if let Some(refusal) = refusal {
        problems.push(format!(
            "{prefix}: the {noun} `{line}` is refused by crumbkit: {refusal}"
        ));
    }
    let adds_nothing = ViewFlag::ALL.into_iter().filter(|flag| {
        typed(flag.id())
            && leaf
                .get_document()
                .is_some_and(|document| document.adds_nothing(*flag, json))
    });
    for flag in adds_nothing {
        problems.push(format!(
            "{prefix}: the {noun} `{line}` types {}, which adds nothing to the command's JSON, so crumbkit prints a note that says so",
            flag.name()
        ));
    }
}

/// Returns the matches of the leaf's command in `matches`, the matches of
/// one command line, and whether the caller typed the argument with a
/// given id there.
///
/// The flag's value sits in the matches of the leaf's command, at the end
/// of the path of subcommands, also when the command line types it before
/// that path. crumbkit's `ViewFlags` gives each view flag an id that starts
/// with `crumbkit_`, such as `ViewFlags::JSON_ID`, so a tool's own argument
/// never counts as a view flag.
fn typed_view_flags(matches: &ArgMatches) -> (&ArgMatches, impl Fn(&str) -> bool + '_) {
    let mut level = matches;
    while let Some((_, next)) = level.subcommand() {
        level = next;
    }
    // The matches of a tool without the view flags do not know their ids,
    // and `value_source` panics on an id that the matches do not know, so
    // `try_contains_id` checks first that the leaf's matches accept it.
    let typed = move |id: &str| {
        matches!(level.try_contains_id(id), Ok(true))
            && level.value_source(id) == Some(ValueSource::CommandLine)
    };
    (level, typed)
}

/// Returns the command line of an example as help prints it: `text`, the
/// tool's name and the leaf's path joined by spaces, followed by each of
/// `words` quoted for a POSIX shell by `crumbkit::help::quote`, such as
/// `shelf books list --author 'Jane Austen'` (ADR-0024).
pub(crate) fn command_line(text: &str, words: &[&str]) -> String {
    let mut line = text.to_owned();
    for &word in words {
        line.push(' ');
        line.push_str(&quote(word));
    }
    line
}

/// Adds a problem to `problems` for each topic of `tool` that breaks a
/// topic rule of [`check_help`].
fn check_topics(command: &Command, tool: &Tool, problems: &mut Vec<String>) {
    let tool_name = command.get_name();
    let topics = tool.get_help().get_topics();
    // clap builds the tree that it parses, so the guides parse against a
    // copy, as the examples do.
    let mut parser = command.clone();
    for (index, topic) in topics.iter().enumerate() {
        let name = topic.name();
        if !is_dashed(name) {
            problems.push(format!("the topic name `{name}` is not {DASHED_NAME}"));
        }
        // `find_subcommand` resolves aliases, as `parse` does.
        if let Some(subcommand) = command.find_subcommand(name) {
            problems.push(format!(
                "the topic `{name}` is a name of the command `{tool_name} {}`, so `{tool_name} help {name}` prints that command's help",
                subcommand.get_name()
            ));
        }
        // crumbkit's `help` prints its own exit-codes topic before it looks
        // for a tool's topic with that name.
        if name == "exit-codes" {
            problems.push(format!(
                "the topic `{name}` has the name of crumbkit's own topic, so `{tool_name} help {name}` prints crumbkit's exit codes in its place"
            ));
        }
        match topic.steps() {
            Some(steps) => guide::check_guide(command, tool, name, steps, &mut parser, problems),
            None if topic.text().trim().is_empty() => {
                problems.push(format!("the topic `{name}` has no text"));
            }
            None => {}
        }
        // Only the second topic with a name reports it, so a name that
        // three topics share is one problem.
        let earlier = topics[..index]
            .iter()
            .filter(|earlier| earlier.name() == name)
            .count();
        if earlier == 1 {
            problems.push(format!(
                "two topics are named `{name}`, and `{tool_name} help {name}` prints only the first"
            ));
        }
    }
}
