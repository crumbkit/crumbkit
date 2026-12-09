use serde_json::{Value, json};

use super::{Hash, Help, Name, Record, Run, SpanId, TraceId, TraceIds, line};
use crate::facts::{Extensions, Written};
use crate::program::{Program, is_program};
use crate::testing::named_tool;
use crate::{Extension, Facts, Key, Label};

const KEY: [u8; 16] = *b"0123456789abcdef";

/// Returns the name `text`, as one of `Name`'s constructors reads it from a
/// tool's command tree or codes.
fn name(text: &str) -> Name {
    Name(text.to_owned())
}

/// Returns the record of a run that reported nothing, as the usage log
/// writes it for a tool whose `main` returned before `parse`.
fn bare() -> Record {
    Record {
        schema: super::SCHEMA.to_owned(),
        tool: name("shelf"),
        version: Some(name("0.0.0")),
        at: "2026-10-07T12:01:07.120Z".to_owned(),
        ms: 41,
        caller: "person",
        program: None,
        session: Hash::new(&KEY, [b"4242".as_slice()]),
        args: Hash::new(&KEY, []),
        trace: TraceIds {
            trace: TraceId::new([0x4b; 16]),
            run: SpanId::new([0x22; 8]),
            parent: None,
        },
        interrupted: false,
        run: Run::default(),
        facts: None,
    }
}

/// Returns the record as the JSON object of its line.
fn parsed(mut record: Record) -> Value {
    serde_json::from_slice(&line(&mut record).unwrap()).unwrap()
}

#[test]
fn a_record_leaves_out_every_field_that_does_not_apply() {
    let record = parsed(bare());

    let mut fields: Vec<&String> = record.as_object().unwrap().keys().collect();
    fields.sort();
    assert_eq!(
        fields,
        [
            "args", "at", "caller", "ms", "run", "schema", "session", "tool", "trace", "version"
        ]
    );
    assert_eq!(record["schema"], "crumbkit/usage/v1");
}

#[test]
fn a_record_writes_every_field_of_the_run_beside_its_own() {
    let mut record = bare();
    record.trace.parent = Some(SpanId::new([
        0x00, 0xf0, 0x67, 0xaa, 0x0b, 0xa9, 0x02, 0xb7,
    ]));
    record.interrupted = true;
    record.run = Run {
        command: Some(name("books show")),
        help: Some(Help::Long),
        flags: vec![name("--json")],
        ids: Some(3),
        unknown_flags: Some(1),
        nearest: Some(name("--fields")),
        alias: true,
        picked: Some(1),
        exit: Some(1),
        code: Some(name("shelf::books::not_found")),
        tolerated: vec![name("shelf::catalogue::locked")],
        out_bytes: Some(1840),
        truncated: true,
        empty: true,
        lock_ms: Some(1234),
        context: Some(Label::new("member")),
    };

    let record = parsed(record);

    assert_eq!(record["trace"], "4b4b4b4b4b4b4b4b4b4b4b4b4b4b4b4b");
    assert_eq!(record["run"], "2222222222222222");
    assert_eq!(record["parent"], "00f067aa0ba902b7");
    assert_eq!(record["command"], "books show");
    assert_eq!(record["help"], "long");
    assert_eq!(record["flags"], json!(["--json"]));
    assert_eq!(record["ids"], 3);
    assert_eq!(record["unknown_flags"], 1);
    assert_eq!(record["nearest"], "--fields");
    assert_eq!(record["alias"], true);
    assert_eq!(record["picked"], 1);
    assert_eq!(record["exit"], 1);
    assert_eq!(record["code"], "shelf::books::not_found");
    assert_eq!(record["tolerated"], json!(["shelf::catalogue::locked"]));
    assert_eq!(record["out_bytes"], 1840);
    assert_eq!(record["truncated"], true);
    assert_eq!(record["empty"], true);
    assert_eq!(record["lock_ms"], 1234);
    assert_eq!(record["context"], "member");
    assert_eq!(record["interrupted"], true);
}

#[test]
fn a_hash_is_sixteen_lowercase_hex_digits_that_change_with_the_key() {
    let hash = Hash::new(&KEY, [b"books".as_slice(), b"list".as_slice()]);
    let other_key = Hash::new(
        b"fedcba9876543210",
        [b"books".as_slice(), b"list".as_slice()],
    );

    let text = serde_json::to_value(&hash).unwrap();
    let text = text.as_str().unwrap();
    assert_eq!(text.len(), 16);
    assert!(
        text.bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
    );
    assert_ne!(serde_json::to_value(&other_key).unwrap(), text);
}

#[test]
fn a_hash_tells_where_one_word_ends_and_the_next_begins() {
    let split = Hash::new(&KEY, [b"ab".as_slice(), b"c".as_slice()]);
    let joined = Hash::new(&KEY, [b"a".as_slice(), b"bc".as_slice()]);

    assert_ne!(
        serde_json::to_value(&split).unwrap(),
        serde_json::to_value(&joined).unwrap()
    );
}

#[test]
fn a_line_ends_with_a_newline_and_a_line_over_1_kib_is_dropped() {
    let mut record = bare();
    let fits = line(&mut record).unwrap();
    assert_eq!(fits.last(), Some(&b'\n'));
    // A command path fills the line to exactly 1 KiB, and one more byte
    // makes it too long.
    let room = super::MAX_LINE - fits.len() - r#","command":"""#.len() + 1;
    record.run.command = Some(name(&"x".repeat(room)));
    assert_eq!(line(&mut record).unwrap().len(), super::MAX_LINE + 1);

    record.run.command = Some(name(&"x".repeat(room + 1)));
    assert_eq!(line(&mut record), None);
}

/// Returns facts that write `labels` route labels of 7 bytes each, such as
/// `/a/{id}`, which fill 10 bytes of the line apiece with their quotes and
/// comma.
fn long_labels(labels: usize) -> Written {
    #[derive(Default)]
    struct Routes(usize);
    impl Extension for Routes {
        fn write(&self, facts: &mut Facts) {
            const ROUTE: Key = Key::new("route");
            const ROUTES: [&str; 16] = [
                "/a/{id}", "/b/{id}", "/c/{id}", "/d/{id}", "/e/{id}", "/f/{id}", "/g/{id}",
                "/h/{id}", "/i/{id}", "/j/{id}", "/k/{id}", "/l/{id}", "/m/{id}", "/n/{id}",
                "/o/{id}", "/p/{id}",
            ];
            for route in ROUTES.iter().take(self.0) {
                facts.label(ROUTE, Label::new(route));
            }
        }
    }
    let mut extensions = Extensions::default();
    extensions.change(|routes: &mut Routes| routes.0 = labels);
    extensions.written().unwrap()
}

#[test]
fn a_record_writes_the_tools_facts_under_their_own_field() {
    let mut record = bare();
    record.facts = Some(long_labels(2));

    assert_eq!(
        parsed(record)["facts"],
        json!({"labels": {"route": ["/a/{id}", "/b/{id}"]}})
    );
}

#[test]
fn a_line_that_its_facts_would_take_over_1_kib_is_written_without_them() {
    let mut record = bare();
    record.run.command = Some(name(&"x".repeat(600)));
    record.facts = Some(long_labels(16));

    let line = parsed(record);

    assert_eq!(line.get("facts"), None);
    assert_eq!(line["command"].as_str().map(str::len), Some(600));
}

#[test]
fn the_checked_in_schema_matches_the_usage_record_schema() {
    // The schema describes the lines that the log writes, as a document's
    // schema describes what the tool prints (ADR-0110).
    let generated = schemars::generate::SchemaSettings::draft2020_12()
        .for_serialize()
        .into_generator()
        .into_root_schema_for::<Record>();
    let generated = serde_json::to_string_pretty(&generated).unwrap() + "\n";
    let checked_in = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/schemas/usage-v1.json"
    ));

    assert_eq!(
        checked_in, generated,
        "schemas/usage-v1.json differs from the generated schema; replace the file with the generated schema"
    );
}

/// Returns the problem of `value` under the checked-in schema's rule for
/// the record's `schema` field, or `None` when the field follows it.
fn schema_field_problem(value: &Value) -> Option<String> {
    let schema: Value = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/schemas/usage-v1.json"
    )))
    .unwrap();
    let rule = &schema["properties"]["schema"];
    let Some(id) = value.as_str() else {
        return Some(format!("{value} is not a string"));
    };
    if let Some(fixed) = rule.get("const")
        && fixed != value
    {
        return Some(format!("{id} is not the const {fixed}"));
    }
    if let Some(pattern) = rule.get("pattern").and_then(Value::as_str)
        && !regex_lite::Regex::new(pattern).unwrap().is_match(id)
    {
        return Some(format!("{id} does not match the pattern {pattern}"));
    }
    None
}

#[test]
fn a_record_with_a_tools_own_schema_id_is_valid_under_the_checked_in_schema() {
    for id in ["shelf/usage/v1", "my-tool/usage/v1", "example.dev/usage/v1"] {
        let mut record = bare();
        record.schema = id.to_owned();

        assert_eq!(schema_field_problem(&parsed(record)["schema"]), None);
    }
}

#[test]
fn a_record_with_another_documents_id_is_invalid_under_the_checked_in_schema() {
    for id in [
        "shelf/failure/v1",
        "shelf/usage/v2",
        "Shelf/usage/v1",
        "/usage/v1",
    ] {
        let mut record = bare();
        record.schema = id.to_owned();

        assert!(
            schema_field_problem(&parsed(record)["schema"]).is_some(),
            "{id}"
        );
    }
}

#[test]
fn a_record_of_a_marked_run_writes_the_program_beside_the_caller() {
    let mut record = bare();
    record.program = Program::new("flightdeck");

    let record = parsed(record);

    assert_eq!(record["program"], "flightdeck");
    assert_eq!(record["caller"], "person");
}

#[test]
fn the_checked_in_schema_admits_exactly_the_program_names_that_the_writer_records() {
    let schema: Value = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/schemas/usage-v1.json"
    )))
    .unwrap();
    let program = &schema["$defs"]["Program"];
    let pattern = regex_lite::Regex::new(program["pattern"].as_str().unwrap()).unwrap();
    let long = "a".repeat(32);
    let too_long = "a".repeat(33);

    for name in [
        "flightdeck",
        "f",
        "cargo-crumbkit",
        "my_tool2",
        long.as_str(),
        "",
        too_long.as_str(),
        "Flightdeck",
        "2fa",
        "-x",
        "flight deck",
        "flightdéck",
    ] {
        assert_eq!(pattern.is_match(name), is_program(name), "{name}");
    }
    assert!(
        schema["required"]
            .as_array()
            .unwrap()
            .iter()
            .all(|field| field != "program")
    );
}

#[test]
fn a_run_with_no_lock_wait_leaves_lock_ms_out_of_its_line() {
    let mut record = bare();
    record.run.add_lock_wait(std::time::Duration::ZERO);

    assert!(parsed(record).get("lock_ms").is_none());
}

#[test]
fn lock_waits_add_up_in_milliseconds_and_saturate() {
    let mut run = Run::default();
    run.add_lock_wait(std::time::Duration::from_millis(40));
    run.add_lock_wait(std::time::Duration::from_micros(2_500));
    assert_eq!(run.lock_ms, Some(42));

    run.add_lock_wait(std::time::Duration::MAX);
    run.add_lock_wait(std::time::Duration::from_millis(1));
    assert_eq!(run.lock_ms, Some(u64::MAX));
}

#[test]
fn a_line_that_passes_the_size_limit_keeps_lock_ms_and_context() {
    let mut record = bare();
    record.run.command = Some(name(&"x".repeat(600)));
    record.run.lock_ms = Some(1234);
    record.run.context = Some(Label::new("member"));
    record.facts = Some(long_labels(16));

    let line = parsed(record);

    assert!(line.get("facts").is_none());
    assert_eq!(line["lock_ms"], 1234);
    assert_eq!(line["context"], "member");
}

#[test]
fn a_record_with_lock_ms_and_context_is_described_by_the_checked_in_schema() {
    let schema: Value = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/schemas/usage-v1.json"
    )))
    .unwrap();
    let required = schema["required"].as_array().unwrap();

    assert_eq!(schema["properties"]["lock_ms"]["type"], "integer");
    assert_eq!(schema["properties"]["lock_ms"]["minimum"], 1);
    assert_eq!(schema["properties"]["context"]["$ref"], "#/$defs/Label");
    assert!(
        !required
            .iter()
            .any(|name| name == "lock_ms" || name == "context")
    );
}

#[test]
fn the_usage_record_and_export_schemas_that_adopting_tools_serve_name_no_tool() {
    for (file, schema) in [
        (
            "usage-v1.json",
            include_str!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/schemas/usage-v1.json"
            )),
        ),
        (
            "self-runs-export-v1.json",
            include_str!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/schemas/self-runs-export-v1.json"
            )),
        ),
    ] {
        assert_eq!(named_tool(schema), None, "{file}");
    }
}
