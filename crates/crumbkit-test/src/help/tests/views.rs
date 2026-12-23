//! Tests for the tool record check of the view flags that a leaf offers: the
//! flags that an example types, and the document that a leaf with effects
//! declares so that `parse` can refuse a flag before the handler runs.

use clap::{Arg, ArgAction, Args as _};
use crumbkit::help::{Effects, Example, Help, Leaf};
use crumbkit::{Batch, Document, Prose, Tool, ViewFlags};

use super::{check_help, leaf, panic_message, shelf};

/// The prose document of `shelf books list` in these tests.
const COUNT: Document<Prose<String>> = Document::new("shelf", "count", 1, "The count.");

#[test]
fn check_tool_fails_on_an_example_that_types_a_view_flag_its_leaf_does_not_offer() {
    const TOOL: Tool = Tool::new().help(
        Help::new().leaves(&[
            leaf(&["books", "list"])
                .examples(&[Example::new(&["--long"], "Count the books at length")])
                .document(COUNT),
            leaf(&["books", "show"]),
            leaf(&["authors", "list"]),
        ]),
    );

    assert_eq!(
        panic_message(|| check_help(&ViewFlags::augment_args(shelf()), &TOOL, &[])).unwrap(),
        "the command tree breaks crumbkit's help rules:\n\
         shelf books list: the example `shelf books list --long` is refused by crumbkit: --long adds the long columns of a table, and this command prints prose"
    );
}

/// A book whose JSON readers expect every field.
#[derive(serde::Serialize, schemars::JsonSchema)]
struct TitledBook {
    /// The book's title.
    title: String,
}

impl crumbkit::Row for TitledBook {
    const COLUMNS: &'static [&'static str] = &["title"];
    const WHOLE: bool = true;
}

#[test]
fn check_tool_fails_on_an_example_that_types_a_view_flag_which_adds_nothing_to_its_json() {
    const WHOLE_BOOKS: Document<Vec<TitledBook>> =
        Document::new("shelf", "whole-books", 1, "The books.");
    const TOOL: Tool = Tool::new().help(
        Help::new().leaves(&[
            leaf(&["books", "list"])
                .examples(&[Example::new(&["--json", "--full"], "Print every book")])
                .document(WHOLE_BOOKS),
            leaf(&["books", "show"]),
            leaf(&["authors", "list"]),
        ]),
    );

    assert_eq!(
        panic_message(|| check_help(&ViewFlags::augment_args(shelf()), &TOOL, &[])).unwrap(),
        "the command tree breaks crumbkit's help rules:\n\
         shelf books list: the example `shelf books list --json --full` types --full, which adds nothing to the command's JSON, so crumbkit prints a note that says so"
    );
}

#[test]
fn check_tool_reports_an_unoffered_flag_below_a_command_that_declares_its_own_json_argument() {
    const TOOL: Tool = Tool::new().help(
        Help::new().leaves(&[
            leaf(&["books", "list"])
                .examples(&[Example::new(&["--full"], "Count every book")])
                .document(COUNT),
            leaf(&["books", "show"]),
            leaf(&["authors", "list"]),
        ]),
    );
    let tool = ViewFlags::augment_args(shelf()).mut_subcommand("books", |books| {
        books.arg(
            Arg::new("json")
                .long("from-json")
                .action(ArgAction::SetTrue),
        )
    });

    assert_eq!(
        panic_message(|| check_help(&tool, &TOOL, &[])).unwrap(),
        "the command tree breaks crumbkit's help rules:\n\
         shelf books list: the example `shelf books list --full` is refused by crumbkit: --full prints every field of every row, and this command prints prose"
    );
}

/// A book whose JSON readers expect every field, with a long column.
#[derive(serde::Serialize, schemars::JsonSchema)]
struct LongBook {
    /// The book's title.
    title: String,
    /// The book's author.
    author: String,
}

impl crumbkit::Row for LongBook {
    const COLUMNS: &'static [&'static str] = &["title"];
    const LONG_COLUMNS: &'static [&'static str] = &["author"];
    const WHOLE: bool = true;
}

#[test]
fn check_tool_fails_on_an_example_that_types_an_offered_view_flag_which_adds_nothing_to_its_json() {
    const LONG_BOOKS: Document<Vec<LongBook>> =
        Document::new("shelf", "long-books", 1, "The books.");
    const TOOL: Tool = Tool::new().help(
        Help::new().leaves(&[
            leaf(&["books", "list"])
                .examples(&[Example::new(&["--json", "--long"], "Print every book")])
                .document(LONG_BOOKS),
            leaf(&["books", "show"]),
            leaf(&["authors", "list"]),
        ]),
    );

    assert_eq!(
        panic_message(|| check_help(&ViewFlags::augment_args(shelf()), &TOOL, &[])).unwrap(),
        "the command tree breaks crumbkit's help rules:\n\
         shelf books list: the example `shelf books list --json --long` types --long, which adds nothing to the command's JSON, so crumbkit prints a note that says so"
    );
}

#[test]
fn an_example_that_types_long_without_json_on_whole_rows_with_long_columns_passes() {
    const LONG_BOOKS: Document<Vec<LongBook>> =
        Document::new("shelf", "long-books", 1, "The books.");
    const TOOL: Tool = Tool::new().help(
        Help::new().leaves(&[
            leaf(&["books", "list"])
                .examples(&[Example::new(&["--long"], "List every book with its author")])
                .document(LONG_BOOKS),
            leaf(&["books", "show"]),
            leaf(&["authors", "list"]),
        ]),
    );

    check_help(&ViewFlags::augment_args(shelf()), &TOOL, &[]);
}

#[test]
fn check_tool_fails_on_a_leaf_that_declares_a_change_and_no_document() {
    const TOOL: Tool = Tool::new().help(Help::new().leaves(&[
        leaf(&["books", "list"]),
        leaf(&["books", "show"]).effects(Effects::additive()),
        leaf(&["authors", "list"]),
    ]));

    assert_eq!(
        panic_message(|| check_help(&ViewFlags::augment_args(shelf()), &TOOL, &[])).unwrap(),
        "the command tree breaks crumbkit's help rules:\n\
         shelf books show: the leaf declares effects that change something and no document, so crumbkit refuses a view flag that the output cannot use only after the change; declare the document with `Leaf::document`, or with `Leaf::stream` for a stream"
    );
}

#[test]
fn a_read_only_leaf_without_a_document_passes() {
    const TOOL: Tool = Tool::new().help(Help::new().leaves(&[
        leaf(&["books", "list"]).effects(Effects::read_only()),
        leaf(&["books", "show"]),
        leaf(&["authors", "list"]),
    ]));

    check_help(&shelf(), &TOOL, &[]);
}

#[test]
fn a_changing_leaf_that_passes_on_a_programs_exit_code_passes_without_a_document() {
    const TOOL: Tool = Tool::new().help(
        Help::new().leaves(&[
            leaf(&["books", "list"]),
            leaf(&["books", "show"])
                .effects(Effects::replacing())
                .passes_on_exit("the editor"),
            leaf(&["authors", "list"]),
        ]),
    );

    check_help(&shelf(), &TOOL, &[]);
}

/// A book's file whose bytes sit under `content` in place of the top level
/// of the row, so its JSON has no `text` or `base64` field.
#[derive(serde::Serialize, schemars::JsonSchema)]
struct NestedFile {
    /// The book's title.
    title: String,
    /// The file's bytes.
    content: crumbkit::Bytes,
}

impl crumbkit::Row for NestedFile {
    const COLUMNS: &'static [&'static str] = &["title"];
}

impl crumbkit::Headed for NestedFile {
    fn bytes(&self) -> Option<&crumbkit::Bytes> {
        Some(&self.content)
    }
}

#[test]
fn check_help_fails_a_headed_row_whose_bytes_field_is_not_flattened_and_names_the_field() {
    const TOOL: Tool = Tool::new().help(
        Help::new().leaves(&[
            leaf(&["books", "list"]).document(
                Document::<Batch<NestedFile, crumbkit::Error>>::new(
                    "shelf",
                    "books-files",
                    1,
                    "The books' files.",
                )
                .headed(),
            ),
            leaf(&["books", "show"]),
            leaf(&["authors", "list"]),
        ]),
    );

    assert_eq!(
        panic_message(|| check_help(&shelf(), &TOOL, &[])).unwrap(),
        "the command tree breaks crumbkit's help rules:\n\
         shelf books list: the field `content` holds the bytes as `text` and `base64` beside the row's other fields, so the JSON of the headed document does not hold them at the top level; mark the `Bytes` field `#[serde(flatten)]`"
    );
}

/// A book's file whose optional bytes sit under `content`, which the schema
/// describes as `anyOf` the bytes and null.
#[derive(serde::Serialize, schemars::JsonSchema)]
struct NestedOptionalFile {
    /// The book's title.
    title: String,
    /// The file's bytes, when it has any.
    content: Option<crumbkit::Bytes>,
}

impl crumbkit::Row for NestedOptionalFile {
    const COLUMNS: &'static [&'static str] = &["title"];
}

impl crumbkit::Headed for NestedOptionalFile {
    fn bytes(&self) -> Option<&crumbkit::Bytes> {
        self.content.as_ref()
    }
}

#[test]
fn check_help_fails_a_headed_row_whose_optional_bytes_field_is_not_flattened_and_names_the_field() {
    const TOOL: Tool = Tool::new().help(
        Help::new().leaves(&[
            leaf(&["books", "list"]).document(
                Document::<Batch<NestedOptionalFile, crumbkit::Error>>::new(
                    "shelf",
                    "books-files",
                    1,
                    "The books' files.",
                )
                .headed(),
            ),
            leaf(&["books", "show"]),
            leaf(&["authors", "list"]),
        ]),
    );

    assert_eq!(
        panic_message(|| check_help(&shelf(), &TOOL, &[])).unwrap(),
        "the command tree breaks crumbkit's help rules:\n\
         shelf books list: the field `content` holds the bytes as `text` and `base64` beside the row's other fields, so the JSON of the headed document does not hold them at the top level; mark the `Bytes` field `#[serde(flatten)]`"
    );
}

/// A book's file whose row type names fields and holds no bytes field.
#[derive(serde::Serialize, schemars::JsonSchema)]
struct TitleOnly {
    /// The book's title.
    title: String,
}

impl crumbkit::Row for TitleOnly {
    const COLUMNS: &'static [&'static str] = &["title"];
}

impl crumbkit::Headed for TitleOnly {
    fn bytes(&self) -> Option<&crumbkit::Bytes> {
        None
    }
}

#[test]
fn check_help_fails_a_headed_row_with_fields_and_no_text_or_base64() {
    const TOOL: Tool = Tool::new().help(
        Help::new().leaves(&[
            leaf(&["books", "list"]).document(
                Document::<Batch<TitleOnly, crumbkit::Error>>::new(
                    "shelf",
                    "books-titles",
                    1,
                    "The books' titles.",
                )
                .headed(),
            ),
            leaf(&["books", "show"]),
            leaf(&["authors", "list"]),
        ]),
    );

    assert_eq!(
        panic_message(|| check_help(&shelf(), &TOOL, &[])).unwrap(),
        "the command tree breaks crumbkit's help rules:\n\
         shelf books list: the row type has fields but no top-level `text` and `base64`, so the JSON of the headed document does not hold the bytes; add a `Bytes` field marked `#[serde(flatten)]`"
    );
}

/// A row type that is transparent over a JSON value, so its schema has no
/// properties.
#[derive(serde::Serialize, schemars::JsonSchema)]
#[serde(transparent)]
struct Report(serde_json::Value);

impl crumbkit::Row for Report {
    const COLUMNS: &'static [&'static str] = &[];
}

impl crumbkit::Headed for Report {
    fn bytes(&self) -> Option<&crumbkit::Bytes> {
        None
    }
}

#[test]
fn check_help_accepts_a_headed_row_type_whose_schema_has_no_properties() {
    const TOOL: Tool = Tool::new().help(
        Help::new().leaves(&[
            leaf(&["books", "list"]).document(
                Document::<Batch<Report, crumbkit::Error>>::new(
                    "shelf",
                    "books-reports",
                    1,
                    "The books' reports.",
                )
                .headed(),
            ),
            leaf(&["books", "show"]),
            leaf(&["authors", "list"]),
        ]),
    );

    check_help(&shelf(), &TOOL, &[]);
}

/// A book's file whose row type names no columns, because the text of a
/// headed document prints the bytes and has no columns.
#[derive(serde::Serialize, schemars::JsonSchema)]
struct BareFile {
    /// The book's title.
    title: String,
    /// The file's bytes.
    #[serde(flatten)]
    content: crumbkit::Bytes,
}

impl crumbkit::Row for BareFile {
    const COLUMNS: &'static [&'static str] = &[];
}

impl crumbkit::Headed for BareFile {
    fn bytes(&self) -> Option<&crumbkit::Bytes> {
        Some(&self.content)
    }
}

/// The batch document of `shelf books list` in these tests, whose row type
/// has no columns.
const BARE_FILES: Document<Batch<BareFile, crumbkit::Error>> =
    Document::new("shelf", "books-files", 1, "The books' files.");

#[test]
fn check_tool_fails_on_a_leaf_whose_batch_is_not_headed_and_whose_row_type_has_no_columns() {
    const TOOL: Tool = Tool::new().help(Help::new().leaves(&[
        leaf(&["books", "list"]).document(BARE_FILES),
        leaf(&["books", "show"]),
        leaf(&["authors", "list"]),
    ]));

    assert_eq!(
        panic_message(|| check_help(&shelf(), &TOOL, &[])).unwrap(),
        "the command tree breaks crumbkit's help rules:\n\
         shelf books list: the row type has no COLUMNS, so the table and the JSON without --full print nothing of each row; name the fields that identify a row in `Row::COLUMNS`"
    );
}

#[test]
fn a_headed_leaf_whose_row_type_has_no_columns_passes() {
    const TOOL: Tool = Tool::new().help(Help::new().leaves(&[
        leaf(&["books", "list"]).document(BARE_FILES.headed()),
        leaf(&["books", "show"]),
        leaf(&["authors", "list"]),
    ]));

    check_help(&shelf(), &TOOL, &[]);
}

/// A query answer that a tool's readers expect whole and that serializes
/// as an array of its values, so it has no fields to name as columns.
#[derive(serde::Serialize, schemars::JsonSchema)]
struct Answer(u32, String);

impl crumbkit::Row for Answer {
    const COLUMNS: &'static [&'static str] = &[];
    const LINE: Option<crumbkit::Line<Self>> =
        Some(crumbkit::Line::new("<COUNT> <NAME>", |_| None));
    const WHOLE: bool = true;
}

/// A query answer like [`Answer`] that declares no text line of its own.
#[derive(serde::Serialize, schemars::JsonSchema)]
struct UnlinedAnswer(u32, String);

impl crumbkit::Row for UnlinedAnswer {
    const COLUMNS: &'static [&'static str] = &[];
    const WHOLE: bool = true;
}

#[test]
fn check_tool_fails_on_a_batch_whose_whole_row_type_has_no_columns_and_no_line() {
    const ANSWERS: Document<Batch<UnlinedAnswer, crumbkit::Error>> =
        Document::new("shelf", "answers", 1, "The answers.");
    const TOOL: Tool = Tool::new().help(Help::new().leaves(&[
        leaf(&["books", "list"]).document(ANSWERS),
        leaf(&["books", "show"]),
        leaf(&["authors", "list"]),
    ]));

    assert_eq!(
        panic_message(|| check_help(&shelf(), &TOOL, &[])).unwrap(),
        "the command tree breaks crumbkit's help rules:\n\
         shelf books list: the row type sets Row::WHOLE and has no COLUMNS and no LINE, so its text has no form for a row; declare the row's own text line in `Row::LINE`"
    );
}

#[test]
fn a_leaf_whose_whole_rows_have_no_fields_passes_without_columns() {
    const ANSWERS: Document<Vec<Answer>> = Document::new("shelf", "answers", 1, "The answers.");
    const TOOL: Tool = Tool::new().help(Help::new().leaves(&[
        leaf(&["books", "list"]).document(ANSWERS),
        leaf(&["books", "show"]),
        leaf(&["authors", "list"]),
    ]));

    check_help(&shelf(), &TOOL, &[]);
}

/// A book that a tool's readers expect whole and whose row type names no
/// columns, although it has fields that could be columns.
#[derive(serde::Serialize, schemars::JsonSchema)]
struct WholeBook {
    /// The book's title.
    title: String,
}

impl crumbkit::Row for WholeBook {
    const COLUMNS: &'static [&'static str] = &[];
    const LINE: Option<crumbkit::Line<Self>> = Some(crumbkit::Line::new("<TITLE>", |_| None));
    const WHOLE: bool = true;
}

#[test]
fn check_tool_fails_on_a_leaf_whose_whole_row_type_has_fields_and_no_columns() {
    const BOOKS: Document<Vec<WholeBook>> = Document::new("shelf", "books", 1, "The books.");
    const TOOL: Tool = Tool::new().help(Help::new().leaves(&[
        leaf(&["books", "list"]).document(BOOKS),
        leaf(&["books", "show"]),
        leaf(&["authors", "list"]),
    ]));

    assert_eq!(
        panic_message(|| check_help(&shelf(), &TOOL, &[])).unwrap(),
        "the command tree breaks crumbkit's help rules:\n\
         shelf books list: the row type has fields and no COLUMNS, so its text prints each row's own line where a table could show its fields; name the fields that identify a row in `Row::COLUMNS`"
    );
}

#[test]
fn check_help_fails_an_example_that_types_fields_without_json_on_a_headed_leaf() {
    const TOOL: Tool = Tool::new().help(
        Help::new().leaves(&[
            leaf(&["books", "list"])
                .examples(&[Example::new(&["--fields", "title"], "List the titles")])
                .document(BARE_FILES.headed()),
            leaf(&["books", "show"]),
            leaf(&["authors", "list"]),
        ]),
    );

    assert_eq!(
        panic_message(|| check_help(&ViewFlags::augment_args(shelf()), &TOOL, &[])).unwrap(),
        "the command tree breaks crumbkit's help rules:\n\
         shelf books list: the example `shelf books list --fields title` is refused by crumbkit: --fields selects the fields of JSON rows, and this command's text prints each answer's bytes"
    );
}

#[test]
fn check_help_passes_an_example_that_types_fields_with_json_on_a_headed_leaf() {
    const TOOL: Tool = Tool::new().help(
        Help::new().leaves(&[
            leaf(&["books", "list"])
                .examples(&[Example::new(
                    &["--json", "--fields", "title"],
                    "Print the titles",
                )])
                .document(BARE_FILES.headed()),
            leaf(&["books", "show"]),
            leaf(&["authors", "list"]),
        ]),
    );

    check_help(&ViewFlags::augment_args(shelf()), &TOOL, &[]);
}

/// A book with a long column, whose rows are not whole.
#[derive(serde::Serialize, schemars::JsonSchema)]
struct NotedBook {
    /// The book's title.
    title: String,
    /// The book's notes.
    notes: String,
}

impl crumbkit::Row for NotedBook {
    const COLUMNS: &'static [&'static str] = &["title"];
    const LONG_COLUMNS: &'static [&'static str] = &["notes"];
}

/// Returns the leaf of `shelf books list` with one example that types
/// `words`, built with `document`.
fn list_leaf(words: &[&'static str], document: impl Fn(Leaf) -> Leaf) -> Leaf {
    let words: &'static [&'static str] = Box::leak(words.to_vec().into_boxed_slice());
    let examples: &'static [Example] =
        Box::leak(vec![Example::new(words, "List the books")].into_boxed_slice());
    document(Leaf::new(&["books", "list"]).examples(examples))
}

/// A kind of leaf in the agreement test: its name and how to declare its
/// document.
type Kind = (&'static str, fn(Leaf) -> Leaf);

/// Returns `shelf()` with the view flags whose ids are in `declared`, as
/// `ViewFlags` declares them. A tool may declare only some of the four,
/// such as `--json` and `--full` (ADR-0115).
fn shelf_with_view_flags(declared: &[&str]) -> clap::Command {
    let flags = ViewFlags::augment_args(clap::Command::new("flags"));
    flags
        .get_arguments()
        .filter(|arg| declared.contains(&arg.get_id().as_str()))
        .fold(shelf(), |command, arg| command.arg(arg.clone()))
}

#[test]
fn check_help_refuses_an_example_exactly_when_parse_refuses_its_view_flags() {
    let kinds: [Kind; 5] = [
        ("no document", |leaf| leaf),
        ("prose", |leaf| leaf.document(COUNT)),
        ("rows", |leaf| {
            leaf.document(Document::<Vec<NotedBook>>::new(
                "shelf",
                "books",
                1,
                "The books.",
            ))
        }),
        ("whole rows", |leaf| {
            leaf.document(Document::<Vec<TitledBook>>::new(
                "shelf",
                "whole-books",
                1,
                "The books.",
            ))
        }),
        ("headed", |leaf| leaf.document(BARE_FILES.headed())),
    ];
    // Each flag with the words that type it, in the order of the bits of
    // `chosen` and `declared` below.
    let flags: [(&str, &[&'static str]); 4] = [
        (ViewFlags::FIELDS_ID, &["--fields", "title"]),
        (ViewFlags::LONG_ID, &["--long"]),
        (ViewFlags::FULL_ID, &["--full"]),
        (ViewFlags::JSON_ID, &["--json"]),
    ];
    let mut disagreements = Vec::new();
    for (kind, document) in kinds {
        // A tool may declare any of the view flags, and an example types
        // only flags that its tool declares.
        for declared in 0..(1u8 << 4) {
            for chosen in (0..(1u8 << 4)).filter(|chosen| chosen & !declared == 0) {
                let ids: Vec<&str> = flags
                    .iter()
                    .enumerate()
                    .filter(|(bit, _)| declared & (1 << bit) != 0)
                    .map(|(_, (id, _))| *id)
                    .collect();
                let words: Vec<&'static str> = flags
                    .iter()
                    .enumerate()
                    .filter(|(bit, _)| chosen & (1 << bit) != 0)
                    .flat_map(|(_, (_, words))| words.iter().copied())
                    .collect();
                let list = list_leaf(&words, document);
                let leaves: &'static [Leaf] = Box::leak(
                    vec![list, leaf(&["books", "show"]), leaf(&["authors", "list"])]
                        .into_boxed_slice(),
                );
                let tool = Tool::new().help(Help::new().leaves(leaves));
                let command = shelf_with_view_flags(&ids);
                let checked = panic_message(|| check_help(&command, &tool, &[]))
                    .is_some_and(|message| message.contains("is refused by crumbkit"));
                let mut out = Vec::new();
                let mut sink = crumbkit::Sink::new(&mut out, Vec::new());
                let line = ["shelf", "books", "list"]
                    .into_iter()
                    .chain(words.iter().copied());
                let parsed = crumbkit::try_parse_to::<()>(&mut sink, command, &tool, line)
                    .map_err(|unparsed| unparsed.print_to(&mut sink));
                let refused = parsed.err().is_some_and(|code| {
                    std::process::ExitCode::from(code) != std::process::ExitCode::SUCCESS
                });
                if checked != refused {
                    disagreements.push(format!(
                        "{kind}, declaring {}, {}: check_help refuses {checked}, parse refuses {refused}",
                        ids.join(" "),
                        words.join(" ")
                    ));
                }
            }
        }
    }
    assert!(disagreements.is_empty(), "{}", disagreements.join("\n"));
}
