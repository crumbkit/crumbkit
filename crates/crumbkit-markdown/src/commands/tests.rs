//! Tests for reading the `<tool>/commands-list/v1` document.

use super::{ArgumentKind, Command, CommandPath, CommandsList, Form, ReadError};

/// Returns the commands of `input`, as [`CommandsList::read`] reads them.
fn read(input: &[u8]) -> Result<Vec<Command>, ReadError> {
    CommandsList::read(input).map(CommandsList::into_commands)
}

/// A document of one command with every field.
const ONE: &str = r#"{"schema":"shelf/commands-list/v1","data":[
{"path":"shelf","about":"Browse","long_about":null,"arguments":[
{"name":"--json","short":null,"value_names":[],"required":false,"many":false,"defaults":[],"possible_values":[],"help":"Print JSON","long_help":null,"global":true,"one_of":[]}],
"examples":[],"columns":[],"form":null,"exits":[],"effects":null}],"total":1}"#;

#[test]
fn a_commands_list_document_gives_its_commands_in_order() {
    let commands = read(ONE.as_bytes()).unwrap();

    assert_eq!(commands.len(), 1);
    assert_eq!(commands[0].path.to_string(), "shelf");
    assert_eq!(commands[0].arguments[0].name(), "--json");
}

#[test]
fn a_document_with_another_schema_id_is_refused_with_that_id() {
    let other = ONE.replace("shelf/commands-list/v1", "shelf/books-list/v1");

    let error = read(other.as_bytes()).unwrap_err();

    assert_eq!(
        error.to_string(),
        "the input is a shelf/books-list/v1 document, which is not the commands-list/v1 document of the tool that its root command names"
    );
}

#[test]
fn input_that_is_not_json_of_the_document_s_shape_is_refused_with_serde_s_error_as_its_source() {
    for input in [
        "PATH  ABOUT\n",
        r#"{"schema":"crumbkit/commands-list/v1","data":[{}],"total":1}"#,
    ] {
        let error = read(input.as_bytes()).unwrap_err();

        assert_eq!(
            error.to_string(),
            "the input is not the document that `commands list --all --json --full` prints"
        );
        assert!(std::error::Error::source(&error).is_some());
    }
}

#[test]
fn one_page_of_a_longer_listing_is_refused_so_no_command_is_left_out() {
    let page = ONE.replace(r#""total":1"#, r#""total":3"#);

    let error = read(page.as_bytes()).unwrap_err();

    assert_eq!(
        error.to_string(),
        "the document holds 1 of 3 commands; list them all with `commands list --all`"
    );
}

#[test]
fn a_page_without_a_total_is_refused_so_no_command_is_left_out() {
    let page = ONE.replace(r#""total":1"#, r#""truncated":true"#);

    let error = read(page.as_bytes()).unwrap_err();

    assert_eq!(
        error.to_string(),
        "the document leaves out commands after its first 1; list them all with `commands list --all`"
    );
}

#[test]
fn a_document_marked_truncated_is_refused_even_when_it_holds_its_total() {
    let cut = ONE.replace(r#""total":1"#, r#""total":1,"truncated":true"#);

    assert!(read(cut.as_bytes()).is_err());
}

#[test]
fn a_document_without_commands_is_refused() {
    let empty = r#"{"schema":"crumbkit/commands-list/v1","data":[],"total":0}"#;

    assert_eq!(
        read(empty.as_bytes()).unwrap_err().to_string(),
        "the document holds no command"
    );
}

#[test]
fn each_form_word_reads_as_its_form_and_an_unknown_word_reads_as_another_form() {
    for (word, form) in [
        ("\"stream\"", Some(Form::Stream)),
        ("\"bytes\"", Some(Form::Bytes)),
        ("\"headed\"", Some(Form::Headed)),
        ("\"document\"", Some(Form::Document)),
        ("\"tabled\"", Some(Form::Other)),
        ("null", None),
    ] {
        let input = ONE.replace("\"form\":null", &format!("\"form\":{word}"));

        let commands = read(input.as_bytes()).unwrap();

        assert_eq!(commands[0].form, form, "{word}");
    }
}

#[test]
fn a_document_whose_component_is_not_its_root_tool_s_name_is_refused_as_another_schema() {
    let other = ONE.replace("shelf/commands-list/v1", "other/commands-list/v1");

    let error = read(other.as_bytes()).unwrap_err();

    assert_eq!(
        error.to_string(),
        "the input is a other/commands-list/v1 document, which is not the commands-list/v1 document of the tool that its root command names"
    );
}

#[test]
fn a_cargo_subcommand_s_document_reads_with_the_name_below_its_root_as_its_component() {
    let cargo = ONE
        .replace("shelf/commands-list/v1", "crumbkit/commands-list/v1")
        .replace(r#""path":"shelf""#, r#""path":"cargo""#)
        .replace(
            r#""effects":null}]"#,
            r#""effects":null},
{"path":"cargo crumbkit","about":null,"long_about":null,"arguments":[],"examples":[],"columns":[],"form":null,"exits":[],"effects":null}]"#,
        )
        .replace(r#""total":1"#, r#""total":2"#);

    assert!(read(cargo.as_bytes()).is_ok());
    let deeper = cargo.replace(r#""path":"cargo crumbkit""#, r#""path":"cargo x crumbkit""#);
    assert!(read(deeper.as_bytes()).is_err());
}

#[test]
fn a_command_s_path_holds_its_words() {
    let three = ONE.replace(r#""path":"shelf""#, r#""path":"shelf books list""#);

    let commands = read(three.as_bytes()).unwrap();

    let path = &commands[0].path;
    assert_eq!(path.words(), ["shelf", "books", "list"]);
    assert_eq!(path.name(), "list");
    assert_eq!(path.to_string(), "shelf books list");
    let parent = CommandPath::parse("shelf  books").unwrap();
    assert!(path.is_child_of(&parent));
    assert!(path.is_below(&CommandPath::parse("shelf").unwrap()));
    assert!(!path.is_child_of(&CommandPath::parse("shelf").unwrap()));
    assert_eq!(parent.child("list"), *path);
    assert_eq!(CommandPath::parse(" \t"), None);
    assert_eq!(CommandPath::from_words(["shelf", "books"]), Some(parent));
    assert_eq!(CommandPath::from_words(["shelf", "two words"]), None);
    assert_eq!(CommandPath::from_words(Vec::<String>::new()), None);
}

#[test]
fn a_path_with_an_empty_word_is_not_a_document() {
    for path in ["shelf  books", "shelf ", ""] {
        let input = ONE.replace(r#""path":"shelf""#, &format!(r#""path":"{path}""#));

        let error = read(input.as_bytes()).unwrap_err();

        assert_eq!(
            error.to_string(),
            "the input is not the document that `commands list --all --json --full` prints",
            "{path:?}"
        );
    }
}

#[test]
fn an_argument_whose_name_starts_with_a_dash_reads_as_a_flag_and_any_other_as_a_positional() {
    let input = ONE.replace(
        r#""name":"--json","short":null"#,
        r#""name":"--limit","short":"-n""#,
    );
    let input = input.replace(
        r#""one_of":[]}]"#,
        r#""one_of":[]},
{"name":"<ID>","short":null,"value_names":["ID"],"required":true,"many":false,"defaults":[],"possible_values":[],"help":null,"long_help":null,"global":false,"one_of":[]}]"#,
    );

    let commands = read(input.as_bytes()).unwrap();

    let [limit, id] = &commands[0].arguments[..] else {
        panic!("two arguments");
    };
    assert_eq!(
        limit.kind,
        ArgumentKind::Flag {
            name: "--limit".to_owned(),
            short: Some("-n".to_owned())
        }
    );
    assert!(limit.is_called("-n") && limit.is_called("--limit"));
    assert_eq!(
        id.kind,
        ArgumentKind::Positional {
            name: "<ID>".to_owned()
        }
    );
    assert!(!id.is_called("<ID>"));
    assert_eq!(commands[0].positionals().count(), 1);
}

#[test]
fn a_row_keeps_its_goal_headings_and_whether_a_flag_s_value_is_optional() {
    let input = ONE
        .replace(
            r#""about":"Browse","#,
            r#""about":"Browse","goals":[{"heading":"Browse the catalogue","commands":["books"]}],"#,
        )
        .replace(r#""global":true,"#, r#""global":true,"value_optional":true,"#);

    let commands = read(input.as_bytes()).unwrap();

    assert_eq!(commands[0].goals[0].heading, "Browse the catalogue");
    assert_eq!(commands[0].goals[0].commands, ["books"]);
    assert!(commands[0].arguments[0].value_optional);
    let plain = read(ONE.as_bytes()).unwrap();
    assert_eq!(plain[0].goals, []);
    assert!(!plain[0].arguments[0].value_optional);
}

#[test]
fn a_branch_s_document_reads_with_the_first_word_of_its_paths_as_its_component() {
    let branch = ONE.replace(r#""path":"shelf""#, r#""path":"shelf books""#);

    assert!(read(branch.as_bytes()).is_ok());
    let third = branch.replace("shelf/commands-list/v1", "list/commands-list/v1");
    assert!(read(third.as_bytes()).is_err());
}
