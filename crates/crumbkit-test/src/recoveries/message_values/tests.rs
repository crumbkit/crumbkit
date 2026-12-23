use clap::{Arg, ArgAction, Command};

use super::{caller_values, is_path, spans, unfielded};
use crumbkit::FieldValue;

#[test]
fn a_whole_word_ends_at_a_space_a_colon_or_a_closing_full_stop() {
    assert_eq!(spans("no book 7.", "7"), vec![8]);
    assert_eq!(spans("books.toml:12: bad", "12"), vec![11]);
    assert_eq!(spans("version 7.5", "7"), Vec::<usize>::new());
    assert_eq!(spans("/srv/a.toml", "a"), Vec::<usize>::new());
    assert_eq!(spans("dilemma", "emma"), Vec::<usize>::new());
}

#[test]
fn a_path_has_a_leading_root_or_a_separator_and_an_extension() {
    for path in [
        "/srv/books",
        "./books",
        "../books",
        "~/books",
        "data/books.toml",
    ] {
        assert!(is_path(path), "{path}");
    }
    for word in [
        "and/or",
        "application/json",
        "src/books",
        "https://example.com/a.json",
        "/",
        "1.5/2.5",
    ] {
        assert!(!is_path(word), "{word}");
    }
}

#[test]
fn the_caller_s_values_leave_out_flag_names_and_fixed_values() {
    let root = Command::new("tool").subcommand(
        Command::new("books").subcommand(
            Command::new("list")
                .arg(Arg::new("author").long("author").short('a'))
                .arg(Arg::new("format").long("format").value_parser(["table"]))
                .arg(Arg::new("long").long("long").action(ArgAction::SetTrue))
                .arg(Arg::new("shelf")),
        ),
    );
    let words: Vec<String> = [
        "books",
        "list",
        "--long",
        "--author",
        "Austen",
        "-a",
        "Eliot",
        "--format=table",
        "north",
    ]
    .map(str::to_owned)
    .to_vec();

    assert_eq!(caller_values(&root, &words), ["Austen", "Eliot", "north"]);
}

#[test]
fn a_value_that_a_field_holds_is_taken_out_before_the_search() {
    let fields = [("path".to_owned(), FieldValue::from("/srv/my books.toml"))];

    assert_eq!(
        unfielded("cannot read /srv/my books.toml", &fields, &[]),
        Vec::<String>::new()
    );
    assert_eq!(
        unfielded("cannot read /srv/other.toml", &fields, &[]),
        ["the path `/srv/other.toml`"]
    );
}
