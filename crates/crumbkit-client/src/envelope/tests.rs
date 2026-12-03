//! An envelope reads as crumbkit prints it and refuses what crumbkit's
//! envelope schema forbids.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{
    Answer, Batch, Cut, Data, Envelope, IgnoredSummary, List, Listing, Next, NextCommand, Prose,
    Single, Total,
};
use crate::{SchemaId, Unreadable};

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
struct Book {
    id: u32,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
struct BookShow(Book);
impl Data for BookShow {
    const SCHEMA: SchemaId = SchemaId::new("shelf", "books-show", 1);
    type Extras = Single;
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(transparent)]
struct Books(Vec<Book>);
impl Data for Books {
    const SCHEMA: SchemaId = SchemaId::new("shelf", "books-list", 1);
    type Extras = Listing;
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(transparent)]
struct BookRows(Vec<Book>);
impl Data for BookRows {
    const SCHEMA: SchemaId = SchemaId::new("shelf", "books-rows", 1);
    type Extras = List;
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
struct Shelves {
    count: u32,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(transparent)]
struct Summed(Vec<Book>);
impl Data for Summed {
    const SCHEMA: SchemaId = SchemaId::new("shelf", "books-summed", 1);
    type Extras = Listing<Shelves>;
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(transparent)]
struct Skimmed(Vec<Book>);
impl Data for Skimmed {
    const SCHEMA: SchemaId = SchemaId::new("shelf", "books-summed", 1);
    type Extras = Listing<IgnoredSummary>;
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(transparent)]
struct Got(Vec<Book>);
impl Data for Got {
    const SCHEMA: SchemaId = SchemaId::new("shelf", "books-get", 1);
    type Extras = Batch;
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(transparent)]
struct Told(String);
impl Data for Told {
    const SCHEMA: SchemaId = SchemaId::new("shelf", "books-tell", 1);
    type Extras = Prose;
}

fn read<D: Data>(value: &Value) -> Result<Envelope<D>, String> {
    serde_json::from_str(&value.to_string()).map_err(|error| error.to_string())
}

fn listing() -> Value {
    json!({"schema": "shelf/books-list/v1", "data": [{"id": 1}], "total": 4, "truncated": true})
}

#[test]
fn a_listing_reads_its_keys_and_writes_back_the_same_json() {
    let mut full = listing();
    full["next"] = json!([{"text": "See more", "commands": [{"call": "shelf books list --page 2"}, {"run": "open x"}]}]);
    full["cut"] = json!({"code": "shelf::output::over_budget", "budget": 100});
    full["dry_run"] = json!(true);
    let full_read = read::<Books>(&full).unwrap();
    assert_eq!(full_read.extras.total, Total::Counted(4));
    assert!(full_read.dry_run);
    assert_eq!(
        full_read.extras.next,
        vec![Next {
            text: "See more".to_owned(),
            commands: vec![
                NextCommand::Call("shelf books list --page 2".to_owned()),
                NextCommand::Run("open x".to_owned())
            ]
        }]
    );
    assert_eq!(
        full_read.extras.cut,
        Some(Cut {
            code: "shelf::output::over_budget".to_owned(),
            budget: 100
        })
    );
    assert_eq!(serde_json::to_value(&full_read).unwrap(), full);
    let plain = read::<Books>(&listing()).unwrap();
    assert_eq!(serde_json::to_value(&plain).unwrap(), listing());
}

#[test]
fn a_cut_or_next_step_with_a_key_the_envelope_schema_forbids_is_refused() {
    // crumbkit's envelope schema sets `additionalProperties: false` on
    // `cut`, each `next` step and each command.
    let mut cut = listing();
    cut["cut"] = json!({"code": "c", "budget": 1, "later": 1});
    assert!(read::<Books>(&cut).is_err());
    let mut step = listing();
    step["next"] = json!([{"text": "t", "commands": [], "later": 1}]);
    assert!(read::<Books>(&step).is_err());
    let mut command = listing();
    command["next"] = json!([{"text": "t", "commands": [{"call": "x", "later": 1}]}]);
    assert!(read::<Books>(&command).is_err());
}

#[test]
fn a_listing_with_no_total_reads_as_uncounted_and_writes_no_total() {
    let mut uncounted = listing();
    uncounted.as_object_mut().unwrap().remove("total");
    let counted = read::<Books>(&uncounted).unwrap();
    assert_eq!(counted.extras.total, Total::Uncounted);
    assert_eq!(serde_json::to_value(&counted).unwrap(), uncounted);
}

#[test]
fn a_null_envelope_key_is_refused() {
    // A24: the schema gives none of these keys a null type.
    for key in ["total", "truncated", "next", "cut", "dry_run"] {
        let mut document = listing();
        document[key] = Value::Null;
        assert!(read::<Books>(&document).is_err(), "{key}");
    }
    let batch = json!({"schema": "shelf/books-get/v1", "data": [], "failures": null});
    assert!(read::<Got>(&batch).is_err());
}

#[test]
fn a_dry_run_of_false_is_refused_because_the_schema_says_true() {
    let mut document = listing();
    document["dry_run"] = json!(false);
    assert!(read::<Books>(&document).is_err());
    document["dry_run"] = json!(true);
    assert!(read::<Books>(&document).unwrap().dry_run);
}

#[test]
fn a_listing_without_truncated_is_refused() {
    let mut document = listing();
    document.as_object_mut().unwrap().remove("truncated");
    assert!(read::<Books>(&document).unwrap_err().contains("truncated"));
}

#[test]
fn a_missing_data_is_refused_and_a_null_data_reaches_the_data_type() {
    // A10.
    let missing = json!({"schema": "shelf/books-show/v1"});
    assert!(read::<BookShow>(&missing).unwrap_err().contains("data"));
    let null = json!({"schema": "shelf/books-show/v1", "data": null});
    assert!(read::<BookShow>(&null).is_err());
}

#[test]
fn a_missing_null_or_non_string_schema_is_refused() {
    // A13.
    for schema in [None, Some(json!(null)), Some(json!(1))] {
        let mut document = json!({"data": {"id": 1}});
        if let Some(schema) = schema.clone() {
            document["schema"] = schema;
        }
        let refused = read::<BookShow>(&document).unwrap_err();
        assert!(refused.contains("schema"), "{schema:?}: {refused}");
    }
}

#[test]
fn another_version_of_the_document_is_refused() {
    let document = json!({"schema": "shelf/books-show/v2", "data": {"id": 1}});
    let refused = read::<BookShow>(&document).unwrap_err();
    assert!(refused.contains("shelf/books-show/v2"), "{refused}");
    assert!(refused.contains("shelf/books-show/v1"), "{refused}");
}

#[test]
fn schema_is_checked_before_data_whatever_the_key_order() {
    // A later version's data does not read as this one, and the schema
    // check names the version first.
    let late = r#"{"data": {"unknown": true}, "schema": "shelf/books-show/v2"}"#;
    let refused = serde_json::from_str::<Envelope<BookShow>>(late).unwrap_err();
    assert!(refused.to_string().contains("v2"), "{refused}");
    let early = r#"{"schema": "shelf/books-show/v1", "data": {"id": 1}}"#;
    let late = r#"{"data": {"id": 1}, "schema": "shelf/books-show/v1"}"#;
    let parse = |text| serde_json::from_str::<Envelope<BookShow>>(text).unwrap();
    assert_eq!(parse(early), parse(late));
}

#[test]
fn a_duplicate_key_is_refused() {
    let doubled = r#"{"schema": "shelf/books-show/v1", "data": {"id": 1}, "data": {"id": 2}}"#;
    assert!(serde_json::from_str::<Envelope<BookShow>>(doubled).is_err());
}

#[test]
fn a_key_of_another_shape_is_refused_as_the_wrong_declared_shape() {
    let failures = json!({"schema": "shelf/books-show/v1", "data": {"id": 1}, "failures": []});
    assert!(
        read::<BookShow>(&failures)
            .unwrap_err()
            .contains("wrong shape")
    );
    let truncated = json!({"schema": "shelf/books-rows/v1", "data": [], "truncated": false});
    assert!(
        read::<BookRows>(&truncated)
            .unwrap_err()
            .contains("wrong shape")
    );
    let cut =
        json!({"schema": "shelf/books-rows/v1", "data": [], "cut": {"code": "c", "budget": 1}});
    assert!(read::<BookRows>(&cut).is_ok());
}

#[test]
fn a_key_outside_the_envelope_is_kept_by_name() {
    let mut document = listing();
    document["later"] = json!(1);
    let kept = read::<Books>(&document).unwrap();
    assert_eq!(kept.unknown_keys(), ["later"]);
    assert_eq!(serde_json::to_value(&kept).unwrap(), listing());
}

#[test]
fn a_listing_summary_is_required_refused_or_ignored_by_its_type() {
    let with = json!({"schema": "shelf/books-summed/v1", "data": [], "truncated": false, "summary": {"count": 2}});
    let without = json!({"schema": "shelf/books-summed/v1", "data": [], "truncated": false});
    assert_eq!(
        read::<Summed>(&with).unwrap().extras.summary,
        Shelves { count: 2 }
    );
    assert!(read::<Summed>(&without).unwrap_err().contains("summary"));
    assert!(read::<Skimmed>(&with).is_ok());
    assert!(read::<Skimmed>(&without).is_ok());
    // An ignored summary writes back what it read, so the reading of a
    // listing whose schema requires `summary` still validates.
    assert_eq!(
        serde_json::to_value(read::<Skimmed>(&with).unwrap()).unwrap(),
        with
    );
    assert_eq!(
        serde_json::to_value(read::<Skimmed>(&without).unwrap()).unwrap(),
        without
    );
    let mut summed = listing();
    summed["summary"] = json!({"count": 2});
    assert!(read::<Books>(&summed).is_err());
    assert_eq!(
        serde_json::to_value(read::<Summed>(&with).unwrap()).unwrap(),
        with
    );
}

#[test]
fn a_batch_and_a_prose_result_require_their_failures() {
    let failure =
        json!({"code": "shelf::books::not_found", "message": "m", "recovery": {"kind": "retry"}});
    let batch = json!({"schema": "shelf/books-get/v1", "data": [{"id": 1}], "failures": [failure]});
    assert_eq!(read::<Got>(&batch).unwrap().extras.failures.len(), 1);
    assert_eq!(
        serde_json::to_value(read::<Got>(&batch).unwrap()).unwrap(),
        batch
    );
    assert!(read::<Got>(&json!({"schema": "shelf/books-get/v1", "data": []})).is_err());
    let prose = json!({"schema": "shelf/books-tell/v1", "data": "Once.", "failures": []});
    assert!(read::<Told>(&prose).is_ok());
    assert!(read::<Told>(&json!({"schema": "shelf/books-tell/v1", "data": "Once."})).is_err());
    // A25: an entry with no recovery makes the batch unreadable.
    let bad = json!({"schema": "shelf/books-get/v1", "data": [], "failures": [{"code": "c", "message": "m"}]});
    assert!(read::<Got>(&bad).is_err());
}

#[test]
fn an_answer_reads_the_failure_document_as_a_whole_with_no_unknown_keys() {
    // A12: the failure's keys are not envelope keys.
    let failure = json!({"schema": "shelf/failure/v1", "code": "shelf::books::not_found", "message": "m", "causes": ["a"], "recovery": {"kind": "retry"}});
    let answer = Answer::<BookShow>::from_slice(failure.to_string().as_bytes()).unwrap();
    let Answer::Failure(read) = &answer else {
        panic!("a failure document is a failure: {answer:?}")
    };
    assert_eq!(read.causes, ["a"]);
    assert_eq!(serde_json::to_value(&answer).unwrap(), failure);
}

#[test]
fn an_answer_names_why_a_document_does_not_read() {
    let from = |text: &str| Answer::<BookShow>::from_slice(text.as_bytes()).unwrap_err();
    assert_eq!(from(" \n"), Unreadable::Empty);
    assert_eq!(from("error: no"), Unreadable::NotJson);
    assert_eq!(from("[1]"), Unreadable::NoSchema);
    assert_eq!(from(r#"{"schema": null}"#), Unreadable::NoSchema);
    assert!(matches!(
        from(r#"{"schema": "board/failure/v1", "code": "c"}"#),
        Unreadable::WrongSchema { .. }
    ));
    assert!(matches!(
        from(r#"{"schema": "shelf/failure/v1", "code": "c"}"#),
        Unreadable::Malformed { .. }
    ));
    assert!(matches!(
        from(r#"{"schema": "shelf/books-show/v1"}"#),
        Unreadable::Malformed { .. }
    ));
}

#[test]
fn an_envelope_reads_through_serde_json_and_names_it_to_another_deserialiser() {
    let value = json!({"schema": "shelf/books-show/v1", "data": {"id": 1}});
    // serde_json's `Value` hands out raw values too.
    assert!(Envelope::<BookShow>::deserialize(value).is_ok());
    let pairs = [("schema", "shelf/books-show/v1")];
    let other: serde::de::value::MapDeserializer<'_, _, serde::de::value::Error> =
        serde::de::value::MapDeserializer::new(pairs.into_iter());
    let refused = Envelope::<BookShow>::deserialize(other).unwrap_err();
    assert!(refused.to_string().contains("serde_json"), "{refused}");
}
