//! Tests for the comparison of two schemas. `cases.json` holds one schema
//! and changes to it, each with KIT-4's answer.

use serde::Deserialize;
use serde_json::{Value, json};

use super::super::breaks::Change;
use super::super::shape::{Pair, differences, edits, patched};

/// The table in `cases.json`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Table {
    /// The schema that every case starts from.
    schema: Value,
    /// The cases.
    cases: Vec<Case>,
}

/// One change of a released schema.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    /// What the case changes.
    name: String,
    /// Whether KIT-4 allows the change under the document's id.
    passes: bool,
    /// Whether the schemas are those of the full form.
    #[serde(default)]
    full: bool,
    /// Edits of the table's schema that give the released schema.
    #[serde(default)]
    before: Vec<Change>,
    /// Edits of the released schema that give the current one.
    edit: Vec<Change>,
}

/// Calls `each` with every case and its two schemas.
fn cases(mut each: impl FnMut(&Case, Pair<'_>)) {
    let table: Table = serde_json::from_str(include_str!("cases.json")).unwrap();
    assert_eq!(table.cases.len(), 122);
    for case in &table.cases {
        let frozen = patched(&table.schema, &case.before).expect(&case.name);
        let current = patched(&frozen, &case.edit).expect(&case.name);
        let pair = Pair {
            frozen: &frozen,
            current: &current,
            full: case.full,
        };
        each(case, pair);
    }
}

/// Returns the places where `current` breaks the shape of `frozen`.
fn places(frozen: &Value, current: &Value) -> Vec<String> {
    let pair = Pair {
        frozen,
        current,
        full: false,
    };
    differences(pair).into_keys().collect()
}

#[test]
fn every_case_has_the_answer_that_the_rule_gives() {
    let mut wrong = Vec::new();
    cases(|case, pair| {
        let found = differences(pair);
        if found.is_empty() != case.passes {
            wrong.push(format!("{}: {:?}", case.name, found.keys()));
        }
    });
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn the_edits_of_every_break_admit_it_and_each_of_them_is_needed() {
    cases(|case, pair| {
        let edits = edits(pair).expect(&case.name);
        assert_eq!(edits.is_empty(), case.passes, "{}", case.name);
        for skipped in 0..=edits.len() {
            let some = edits.iter().enumerate();
            let some = some.filter(|(index, _)| *index != skipped);
            let clean = patched(pair.frozen, some.map(|(_, edit)| edit)).is_some_and(|frozen| {
                let frozen = &frozen;
                differences(Pair { frozen, ..pair }).is_empty()
            });
            assert_eq!(clean, skipped == edits.len(), "{}: {edits:?}", case.name);
        }
    });
}

#[test]
fn the_order_of_keywords_is_no_change() {
    let frozen = serde_json::from_str(r#"{"type": "string", "maxLength": 3}"#).unwrap();
    let current = serde_json::from_str(r#"{"maxLength": 3, "type": "string"}"#).unwrap();

    assert_eq!(places(&frozen, &current), [""; 0]);
}

/// Returns a document that refuses unknown fields, with an open object two
/// levels below its root.
fn closed_root() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "properties": {
            "limits": {
                "type": "object",
                "properties": { "days": { "$ref": "#/$defs/Days" } },
            },
        },
        "$defs": {
            "Days": { "type": "object", "properties": { "most": { "type": "integer" } } },
        },
    })
}

#[test]
fn a_document_that_refuses_unknown_fields_gains_none_at_any_depth() {
    for (path, schema) in [
        ("/properties", "/properties/note"),
        (
            "/properties/limits/properties",
            "/properties/limits/properties/note",
        ),
        ("/$defs/Days/properties", "/$defs/Days/properties/note"),
    ] {
        let frozen = closed_root();
        let mut current = closed_root();
        current.pointer_mut(path).unwrap()["note"] = json!({ "type": "string" });
        assert_eq!(places(&frozen, &current), [schema]);

        let mut open = [frozen, current];
        for schema in &mut open {
            schema
                .as_object_mut()
                .unwrap()
                .remove("additionalProperties");
        }
        assert_eq!(places(&open[0], &open[1]), [""; 0], "{path}");
    }
}

#[test]
fn a_root_that_refers_to_a_closed_object_closes_every_object_below_it() {
    let schema = |fields: Value| {
        json!({
            "$ref": "#/$defs/Config",
            "$defs": {
                "Config": {
                    "type": "object",
                    "additionalProperties": false,
                    "properties": { "limits": { "$ref": "#/$defs/Limits" } },
                },
                "Limits": { "type": "object", "properties": fields },
            },
        })
    };
    let days = json!({ "type": "integer" });

    assert_eq!(
        places(
            &schema(json!({ "days": days })),
            &schema(json!({ "days": days, "note": { "type": "string" } }))
        ),
        ["/$defs/Limits/properties/note"]
    );
    let endless = json!({ "$ref": "#/$defs/A", "$defs": { "A": { "$ref": "#/$defs/A" } } });
    assert_eq!(places(&endless, &endless), [""; 0]);
}

#[test]
fn a_document_that_refuses_unknown_fields_may_reword_a_description() {
    let mut current = closed_root();
    current["description"] = "Another sentence.".into();
    current["$defs"]["Days"]["properties"]["most"]["description"] = "A new sentence.".into();

    assert_eq!(places(&closed_root(), &current), [""; 0]);
}

#[test]
fn a_nested_object_that_refuses_unknown_fields_closes_only_itself() {
    let frozen = json!({
        "type": "object",
        "properties": {
            "step": {
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "run": { "type": "object", "properties": { "line": { "type": "string" } } },
                },
            },
        },
    });
    let note = json!({ "type": "string" });

    let mut current = frozen.clone();
    let step = &mut current["properties"]["step"]["properties"];
    step["run"]["properties"]["note"] = note.clone();
    assert_eq!(places(&frozen, &current), [""; 0]);

    current["properties"]["step"]["properties"]["note"] = note;
    assert_eq!(
        places(&frozen, &current),
        ["/properties/step/properties/note"]
    );
}

#[test]
fn a_definition_whose_name_a_reference_encodes_is_compared() {
    let schema = |limit: u32| {
        json!({
            "$ref": "#/$defs/Page%3CBook%3E",
            "$defs": { "Page<Book>": { "type": "string", "maxLength": limit } },
        })
    };

    assert_eq!(
        places(&schema(3), &schema(4)),
        ["/$defs/Page<Book>/maxLength"]
    );
}

#[test]
fn definitions_that_refer_to_each_other_are_compared_once() {
    let schema = |word: &str| {
        json!({
            "$ref": "#/$defs/Shelf",
            "$defs": {
                "Shelf": {
                    "type": "object",
                    "properties": { "books": { "items": { "$ref": "#/$defs/Book" } } },
                },
                "Book": {
                    "type": "object",
                    "properties": { "on": { "$ref": "#/$defs/Shelf" }, "id": { "type": word } },
                },
            },
        })
    };

    assert_eq!(places(&schema("string"), &schema("string")), [""; 0]);
    assert_eq!(
        places(&schema("string"), &schema("integer")),
        ["/$defs/Book/properties/id/type"]
    );
}

#[test]
fn a_new_field_below_not_is_a_break() {
    let frozen = json!({
        "not": { "$ref": "#/$defs/Book" },
        "$defs": { "Book": { "type": "object", "properties": { "id": { "type": "string" } } } },
    });
    let mut current = frozen.clone();
    current["$defs"]["Book"]["properties"]["note"] = json!({ "type": "string" });

    assert_eq!(places(&frozen, &current), ["/$defs/Book/properties/note"]);
}

#[test]
fn a_new_definition_that_a_break_uses_is_part_of_its_edits() {
    let frozen = json!({ "type": "array", "items": { "type": "string" } });
    let current = json!({
        "type": "array",
        "items": { "$ref": "#/$defs/Book" },
        "$defs": {
            "Book": { "type": "object", "properties": { "by": { "$ref": "#/$defs/Author" } } },
            "Author": { "type": "string" },
        },
    });
    let pair = Pair {
        frozen: &frozen,
        current: &current,
        full: false,
    };

    let edits = edits(pair).unwrap();

    let paths: Vec<&str> = edits.iter().map(Change::path).collect();
    assert!(paths.contains(&"/$defs/Author"), "{paths:?}");
    let made = patched(&frozen, &edits).unwrap();
    assert_eq!(places(&made, &current), [""; 0]);
}

#[test]
fn a_definition_that_splits_in_two_has_no_edits() {
    let schema = |second: &str| {
        json!({
            "properties": {
                "a": { "$ref": "#/$defs/Name" },
                "b": { "$ref": second },
            },
            "$defs": { "Name": { "type": "string" }, "Id": { "type": "integer" } },
        })
    };
    let (frozen, current) = (schema("#/$defs/Name"), schema("#/$defs/Id"));
    let pair = Pair {
        frozen: &frozen,
        current: &current,
        full: false,
    };

    assert_eq!(places(&frozen, &current), ["/$defs/Name/type"]);
    assert_eq!(edits(pair), None);
}
