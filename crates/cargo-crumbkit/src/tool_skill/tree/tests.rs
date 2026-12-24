//! Tests for reading a tool's command tree.

use serde_json::{Value, json};

use super::{CommandPath, Tree};

/// Returns the argument row called `name`, with `fields` over its defaults.
pub(crate) fn argument(name: &str, fields: &Value) -> Value {
    let mut row = json!({
        "name": name, "short": null, "value_names": [], "required": false, "many": false,
        "defaults": [], "possible_values": [], "help": null, "long_help": null,
        "global": false, "one_of": [],
    });
    merge(&mut row, fields);
    row
}

/// Returns the command row at `path` with `arguments`, and `fields` over
/// its defaults.
pub(crate) fn command(path: &str, arguments: &[Value], fields: &Value) -> Value {
    let mut row = json!({
        "path": path, "about": null, "long_about": null, "arguments": arguments,
        "examples": [], "columns": [], "form": null, "exits": [], "effects": null,
    });
    merge(&mut row, fields);
    row
}

/// Returns the bytes of the whole `<tool>/commands-list/v1` document of
/// `rows`, whose component is the first word of the root's path.
pub(crate) fn document(rows: &[Value]) -> Vec<u8> {
    let tool = rows
        .first()
        .and_then(|row| row["path"].as_str())
        .and_then(|path| path.split(' ').next())
        .unwrap_or_default();
    let schema = format!("{tool}/commands-list/v1");
    serde_json::to_vec(&json!({"schema": schema, "data": rows, "total": rows.len()})).unwrap()
}

/// Returns the bytes of `short`, a `<tool>/commands-list/v1` document whose
/// rows and arguments give only the fields that a test needs, as a whole
/// document: each row and argument gets the fields it leaves out, with
/// their defaults, and the document gets its `total`.
pub(crate) fn whole(short: &str) -> Vec<u8> {
    let mut document: Value = serde_json::from_str(short).unwrap();
    let rows = document["data"].as_array_mut().unwrap();
    for row in rows.iter_mut() {
        let given = std::mem::take(row);
        let path = given["path"].as_str().unwrap().to_owned();
        let arguments: Vec<Value> = given["arguments"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .iter()
            .map(|given| argument(given["name"].as_str().unwrap(), given))
            .collect();
        *row = command(&path, &arguments, &given);
        row["arguments"] = Value::Array(arguments);
    }
    let total = rows.len();
    if document.get("total").is_none() {
        document["total"] = json!(total);
    }
    serde_json::to_vec(&document).unwrap()
}

/// Sets each field of `fields` on `row`.
fn merge(row: &mut Value, fields: &Value) {
    if let (Some(row), Some(fields)) = (row.as_object_mut(), fields.as_object()) {
        for (key, value) in fields {
            row.insert(key.clone(), value.clone());
        }
    }
}

/// Returns the path of `line`.
pub(crate) fn path(line: &str) -> CommandPath {
    CommandPath::parse(line).unwrap()
}

/// A `shelf/commands-list/v1` document of three commands.
fn shelf() -> Vec<u8> {
    document(&[
        command(
            "shelf",
            &[argument("--json", &json!({"global": true}))],
            &json!({"about": "Browse"}),
        ),
        command("shelf books", &[], &json!({"about": "Books"})),
        command(
            "shelf books show",
            &[
                argument(
                    "<ID>",
                    &json!({"value_names": ["ID"], "required": true, "many": true}),
                ),
                argument("--from", &json!({"short": "-f", "value_names": ["FILE"]})),
            ],
            &json!({"about": "Show"}),
        ),
    ])
}

#[test]
fn a_commands_document_gives_the_root_s_name_each_command_and_its_arguments() {
    let tree = Tree::read(&shelf()).unwrap();

    assert_eq!(tree.name(), "shelf");
    let show = tree.command(&path("shelf books show")).unwrap();
    let names: Vec<&str> = show.arguments.iter().map(super::Argument::name).collect();
    assert_eq!(names, ["<ID>", "--from"]);
    assert!(show.arguments[1].is_called("-f"));
    assert!(show.arguments[1].is_called("--from"));
    assert!(!show.arguments[0].is_called("<ID>"));
    assert_eq!(show.positionals().count(), 1);
    assert!(tree.command(&path("shelf books list")).is_none());
}

#[test]
fn a_command_has_subcommands_when_a_row_sits_one_word_below_it() {
    let tree = Tree::read(&shelf()).unwrap();

    assert!(tree.has_subcommands(&path("shelf")));
    assert!(tree.has_subcommands(&path("shelf books")));
    assert!(!tree.has_subcommands(&path("shelf books show")));
    assert!(!tree.has_subcommands(&path("shelf book")));
}

#[test]
fn a_refused_document_gives_the_reason_it_was_refused() {
    let shelf = String::from_utf8(shelf()).unwrap();
    let other = shelf.replace("shelf/commands-list/v1", "till/commands-list/v1");
    let books = shelf.replace("shelf/commands-list/v1", "shelf/books-list/v1");

    for (input, reason) in [
        (
            other.as_bytes(),
            "the input is a till/commands-list/v1 document, which is not the commands-list/v1 document of the tool that its root command names",
        ),
        (
            books.as_bytes(),
            "the input is a shelf/books-list/v1 document, which is not the commands-list/v1 document of the tool that its root command names",
        ),
        (
            b"PATH  ABOUT\n".as_slice(),
            "the input is not the document that `commands list --all --json --full` prints",
        ),
        (
            br#"{"schema":"shelf/commands-list/v1","data":[],"total":0}"#.as_slice(),
            "the document holds no command",
        ),
    ] {
        assert_eq!(Tree::read(input).unwrap_err().to_string(), reason);
    }
}

#[test]
fn a_command_keeps_its_about_text_and_goal_headings() {
    let shelf = String::from_utf8(shelf()).unwrap();
    let document = shelf.replace(
        r#""about":"Browse","#,
        r#""about":"Browse","goals":[{"heading":"Browse the catalogue","commands":["books"]}],"#,
    );
    let tree = Tree::read(document.as_bytes()).unwrap();

    assert_eq!(tree.root().about.as_deref(), Some("Browse"));
    assert_eq!(tree.root().goals[0].heading, "Browse the catalogue");
    assert_eq!(tree.root().goals[0].commands, ["books"]);
    assert_eq!(tree.command(&path("shelf books")).unwrap().goals, []);
    let paths: Vec<String> = tree
        .commands()
        .map(|command| command.path.to_string())
        .collect();
    assert_eq!(paths, ["shelf", "shelf books", "shelf books show"]);
}

#[test]
fn a_flag_resolves_on_its_command_or_as_a_global_of_a_command_above_it() {
    let tree = Tree::read(&shelf()).unwrap();

    let from = tree.flag(&path("shelf books show"), "-f").unwrap();
    assert_eq!(from.name(), "--from");
    assert_eq!(
        tree.flag(&path("shelf books show"), "--json")
            .unwrap()
            .name(),
        "--json"
    );
    assert!(tree.flag(&path("shelf books show"), "--all").is_none());
    assert!(tree.flag(&path("shelf books"), "--from").is_none());
}

/// A `shelf/commands-list/v1` document whose `shelf call` runs the
/// capabilities of shelf's plugins, each named `<group>.<name>`.
fn dispatcher() -> Vec<u8> {
    let rows: Vec<Value> = [
        "shelf",
        "shelf call",
        "shelf call books.add",
        "shelf call books.list",
        "shelf call booksellers.find",
        "shelf books",
        "shelf books list",
    ]
    .into_iter()
    .map(|line| command(line, &[], &json!({})))
    .collect();
    document(&rows)
}

#[test]
fn a_command_is_a_dispatcher_when_a_subcommand_one_word_below_it_holds_a_dot() {
    let tree = Tree::read(&dispatcher()).unwrap();

    assert!(tree.is_dispatcher(&path("shelf call")));
    assert!(!tree.is_dispatcher(&path("shelf")));
    assert!(!tree.is_dispatcher(&path("shelf books")));
}

#[test]
fn a_group_of_a_dispatcher_holds_the_subcommands_whose_names_start_with_it_and_a_dot() {
    let tree = Tree::read(&dispatcher()).unwrap();

    assert!(tree.has_group(&path("shelf call"), "books"));
    assert!(tree.has_group(&path("shelf call"), "booksellers"));
    assert!(!tree.has_group(&path("shelf call"), "book"));
    assert!(!tree.has_group(&path("shelf call"), "loans"));
    assert!(!tree.has_group(&path("shelf"), "books"));
}
