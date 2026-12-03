//! The steps of `check_reader_fixture` after the schema and the fixture are
//! read: validation, the minimal copy, the round trip and the probes.

use crumbkit_client::{Answer, Data};
use serde::Serialize;
use serde_json::{Map, Value};

use super::Exempt;

/// The keys whose absence crumbkit defines as empty, which the zero, null
/// and new-kind probes leave alone: an envelope's `next` and a failure's
/// arrays and map, which crumbkit prints only when they hold something.
const EMPTY_WHEN_ABSENT: [&str; 6] = [
    "/next",
    "*/causes",
    "*/fields",
    "*/labels",
    "*/related",
    "*/alternatives",
];

/// One property of the fixture that the schema describes.
#[derive(Debug)]
struct Property {
    /// The property's JSON pointer in the fixture.
    pointer: String,
    /// The pointer with `*` for each array index.
    pattern: String,
    /// Whether the schema requires the property.
    required: bool,
    /// Whether the schema forbids `null` for it.
    forbids_null: bool,
}

/// What reading a document gave: the reading written back as JSON with its
/// unknown envelope keys, or the error.
type Reading = Result<(Value, Vec<String>), String>;

/// One probe of steps 6 to 8: given the fixture, a property and the reader,
/// the problem it finds.
type Probe = fn(&Value, &Property, &dyn Fn(&Value) -> Reading) -> Option<String>;

/// Reads `document` as `Answer<D>` and writes the reading back.
fn read<D>(document: &Value) -> Reading
where
    D: Data + Serialize,
    D::Extras: Serialize,
{
    let answer = Answer::<D>::from_slice(document.to_string().as_bytes())
        .map_err(|error| error.to_string())?;
    let unknown = match &answer {
        Answer::Document(envelope) => envelope.unknown_keys().to_vec(),
        Answer::Failure(_) => Vec::new(),
    };
    let written = serde_json::to_value(&answer).map_err(|error| error.to_string())?;
    Ok((written, unknown))
}

/// Runs steps 2 to 9 and returns the problems of the first step that fails.
pub(super) fn run<D>(schema: &Value, document: &Value, exempt: &[Exempt]) -> Vec<String>
where
    D: Data + Serialize,
    D::Extras: Serialize,
{
    let validator = match jsonschema::validator_for(schema) {
        Ok(validator) => validator,
        Err(error) => {
            return vec![format!(
                "step 1, pinned schema: it does not compile: {error}"
            )];
        }
    };
    let invalid = |value: &Value| -> Vec<String> {
        validator
            .iter_errors(value)
            .map(|error| format!("{} at `{}`", error, error.instance_path()))
            .collect()
    };
    let errors = invalid(document);
    if !errors.is_empty() {
        return prefixed("step 2, fixture valid", errors);
    }
    let full = match read::<D>(document) {
        Ok((written, unknown)) if unknown.is_empty() => written,
        Ok((_, unknown)) => {
            return vec![format!(
                "step 3, fixture reads cleanly: the reading has unknown envelope keys {unknown:?}"
            )];
        }
        Err(error) => return vec![format!("step 3, fixture reads cleanly: {error}")],
    };
    let mut properties = Vec::new();
    walk(schema, schema, document, "", &mut properties);
    let mut minimal = document.clone();
    for property in properties
        .iter()
        .rev()
        .filter(|property| !property.required)
    {
        delete(&mut minimal, &property.pointer);
    }
    let errors = invalid(&minimal);
    if !errors.is_empty() {
        return prefixed("step 4, minimal copy validates", errors);
    }
    let least = match read::<D>(&minimal) {
        Ok((written, _)) => written,
        Err(error) => return vec![format!("step 4, minimal copy reads: {error}")],
    };
    let mut problems = Vec::new();
    for (name, input, output) in [
        ("fixture", document, &full),
        ("minimal copy", &minimal, &least),
    ] {
        added_keys(input, output, "", &mut problems);
        problems.extend(
            invalid(output)
                .into_iter()
                .map(|error| format!("the {name}'s reading does not validate: {error}")),
        );
    }
    if !problems.is_empty() {
        return prefixed("step 5, round trip", problems);
    }
    let probed: Vec<&Property> = properties
        .iter()
        .filter(|property| !is_exempt(&property.pattern, exempt))
        .collect();
    let steps: [(&str, Probe); 3] = [
        ("step 6, zero probe", zero_probe),
        ("step 7, null probe", null_probe),
        ("step 8, required-key probe", required_probe),
    ];
    for (step, probe) in steps {
        let problems: Vec<String> = probed
            .iter()
            .filter_map(|property| probe(document, property, &read::<D>))
            .collect();
        if !problems.is_empty() {
            return prefixed(step, problems);
        }
    }
    prefixed(
        "step 9, new-field and new-kind probes",
        new_probes::<D>(document, exempt),
    )
}

/// Prefixes each problem with its step.
fn prefixed(step: &str, problems: Vec<String>) -> Vec<String> {
    problems
        .into_iter()
        .map(|problem| format!("{step}: {problem}"))
        .collect()
}

/// Reports whether the probes leave the property with `pattern` alone.
fn is_exempt(pattern: &str, exempt: &[Exempt]) -> bool {
    exempt.iter().any(|exempt| exempt.pointer == pattern)
        || EMPTY_WHEN_ABSENT
            .iter()
            .any(|known| match known.strip_prefix('*') {
                Some(suffix) => pattern.ends_with(suffix),
                None => pattern == *known,
            })
}

/// Step 6 for one property: an optional property's deleted reading differs
/// from its zero reading.
fn zero_probe(
    document: &Value,
    property: &Property,
    read: &dyn Fn(&Value) -> Reading,
) -> Option<String> {
    if property.required {
        return None;
    }
    let zero = zero_of(document.pointer(&property.pointer)?)?;
    let deleted = changed(document, &property.pointer, None);
    let zeroed = changed(document, &property.pointer, Some(zero.clone()));
    match (read(&deleted), read(&zeroed)) {
        (Ok(a), Ok(b)) if a == b => Some(format!(
            "`{}`: the reading with the key deleted equals the reading with {zero}, so the reader turns an absent value into {zero}",
            property.pointer
        )),
        _ => None,
    }
}

/// Step 7 for one property: its null reading differs from its deleted
/// reading and from its zero reading, and a null the schema forbids does
/// not read.
fn null_probe(
    document: &Value,
    property: &Property,
    read: &dyn Fn(&Value) -> Reading,
) -> Option<String> {
    let current = document.pointer(&property.pointer)?;
    if current.is_null() {
        return None;
    }
    let nulled = read(&changed(document, &property.pointer, Some(Value::Null)));
    if property.forbids_null && nulled.is_ok() {
        return Some(format!(
            "`{}`: the schema forbids null, and the reader reads a null",
            property.pointer
        ));
    }
    let Ok(nulled) = nulled else {
        return None;
    };
    if read(&changed(document, &property.pointer, None)).is_ok_and(|deleted| deleted == nulled) {
        return Some(format!(
            "`{}`: the reading with null equals the reading with the key deleted",
            property.pointer
        ));
    }
    let zero = zero_of(current)?;
    read(&changed(document, &property.pointer, Some(zero.clone())))
        .is_ok_and(|zeroed| zeroed == nulled)
        .then(|| {
            format!(
                "`{}`: the reading with null equals the reading with {zero}, so the reader turns a null into {zero}",
                property.pointer
            )
        })
}

/// Step 8 for one property: deleting a required key is an error.
fn required_probe(
    document: &Value,
    property: &Property,
    read: &dyn Fn(&Value) -> Reading,
) -> Option<String> {
    if !property.required {
        return None;
    }
    read(&changed(document, &property.pointer, None))
        .ok()
        .map(|_| {
            format!(
                "`{}`: the schema requires the key, and the reader reads the document without it",
                property.pointer
            )
        })
}

/// Step 9: an added field and an unknown kind read.
fn new_probes<D>(document: &Value, exempt: &[Exempt]) -> Vec<String>
where
    D: Data + Serialize,
    D::Extras: Serialize,
{
    let mut problems = Vec::new();
    let mut widened = document.clone();
    add_probe_field(&mut widened);
    if let Err(error) = read::<D>(&widened) {
        problems.push(format!(
            "the fixture with `zz_probe: 1` in every object does not read: {error}"
        ));
    }
    let mut kinds = Vec::new();
    find_kinds(document, "", &mut kinds);
    for pointer in kinds {
        if is_exempt(&pattern_of(&pointer), exempt) {
            continue;
        }
        let probed = changed(document, &pointer, Some(Value::from("zz_probe")));
        if let Err(error) = read::<D>(&probed) {
            problems.push(format!(
                "`{pointer}`: an unknown kind does not read: {error}"
            ));
        }
    }
    problems
}

/// Returns the zero of `value`'s type, or `None` for `null`.
fn zero_of(value: &Value) -> Option<Value> {
    Some(match value {
        Value::Null => return None,
        Value::Bool(_) => Value::Bool(false),
        Value::Number(_) => Value::from(0),
        Value::String(_) => Value::from(""),
        Value::Array(_) => Value::Array(Vec::new()),
        Value::Object(_) => Value::Object(Map::new()),
    })
}

/// Returns `document` with the key at `pointer` set to `value`, or deleted
/// for `None`.
fn changed(document: &Value, pointer: &str, value: Option<Value>) -> Value {
    let mut copy = document.clone();
    match value {
        None => delete(&mut copy, pointer),
        Some(value) => {
            if let Some(slot) = copy.pointer_mut(pointer) {
                *slot = value;
            }
        }
    }
    copy
}

/// Deletes the key at `pointer`, whose parent is an object.
fn delete(document: &mut Value, pointer: &str) {
    let Some((parent, key)) = pointer.rsplit_once('/') else {
        return;
    };
    if let Some(Value::Object(map)) = document.pointer_mut(parent) {
        map.remove(&unescape(key));
    }
}

/// Returns a pointer segment with `~1` and `~0` read back.
fn unescape(segment: &str) -> String {
    segment.replace("~1", "/").replace("~0", "~")
}

/// Returns a pointer segment with `~` and `/` escaped.
fn escape(segment: &str) -> String {
    segment.replace('~', "~0").replace('/', "~1")
}

/// Returns `pointer` with each array index as `*`.
fn pattern_of(pointer: &str) -> String {
    pointer
        .split('/')
        .map(|segment| {
            if !segment.is_empty() && segment.bytes().all(|byte| byte.is_ascii_digit()) {
                "*"
            } else {
                segment
            }
        })
        .collect::<Vec<_>>()
        .join("/")
}

/// Adds a property to `out` for each key of `instance` that `node`
/// describes, and walks into each one. Nodes under `oneOf` and `anyOf` are
/// left whole, because a key that one branch makes optional another may
/// require.
fn walk(root: &Value, node: &Value, instance: &Value, pointer: &str, out: &mut Vec<Property>) {
    let node = resolve(root, node);
    if node.get("oneOf").is_some() || node.get("anyOf").is_some() {
        return;
    }
    match instance {
        Value::Object(fields) => {
            let Some(Value::Object(properties)) = node.get("properties") else {
                return;
            };
            let required: Vec<&str> = node
                .get("required")
                .and_then(Value::as_array)
                .map(|names| names.iter().filter_map(Value::as_str).collect())
                .unwrap_or_default();
            for (key, value) in fields {
                let Some(sub) = properties.get(key) else {
                    continue;
                };
                let sub = resolve(root, sub);
                let child = format!("{pointer}/{}", escape(key));
                out.push(Property {
                    pattern: pattern_of(&child),
                    pointer: child.clone(),
                    required: required.contains(&key.as_str()),
                    forbids_null: forbids_null(sub),
                });
                walk(root, sub, value, &child, out);
            }
        }
        Value::Array(items) => {
            if let Some(item) = node.get("items") {
                for (index, value) in items.iter().enumerate() {
                    walk(root, item, value, &format!("{pointer}/{index}"), out);
                }
            }
        }
        _ => {}
    }
}

/// Reports whether `node` forbids `null`: its `type` leaves out `"null"`, or
/// its `const` or `enum` holds no `null`. A node with none of these allows
/// any value.
fn forbids_null(node: &Value) -> bool {
    if let Some(kind) = node.get("type") {
        return match kind {
            Value::String(kind) => kind != "null",
            Value::Array(kinds) => !kinds.iter().any(|kind| kind == "null"),
            _ => false,
        };
    }
    if let Some(constant) = node.get("const") {
        return !constant.is_null();
    }
    if let Some(Value::Array(values)) = node.get("enum") {
        return !values.iter().any(Value::is_null);
    }
    false
}

/// Returns `node` with a local `$ref` followed, such as `#/$defs/Row` or an
/// `$anchor` such as `#related`, and a lone `allOf` entry taken out.
fn resolve<'a>(root: &'a Value, node: &'a Value) -> &'a Value {
    let mut node = node;
    // A `$ref` chain longer than the schema has nodes is a cycle; eight
    // steps cover every chain crumbkit's schemas hold.
    for _ in 0..8 {
        if let Some(Value::String(reference)) = node.get("$ref") {
            let target = match reference.strip_prefix("#/") {
                Some(path) => root.pointer(&format!("/{path}")),
                None => reference
                    .strip_prefix('#')
                    .and_then(|anchor| find_anchor(root, anchor)),
            };
            match target {
                Some(target) => node = target,
                None => return node,
            }
        } else if let Some(Value::Array(all)) = node.get("allOf")
            && all.len() == 1
            && node.get("properties").is_none()
        {
            node = &all[0];
        } else {
            return node;
        }
    }
    node
}

/// Returns the node of `root` whose `$anchor` is `anchor`.
fn find_anchor<'a>(root: &'a Value, anchor: &str) -> Option<&'a Value> {
    match root {
        Value::Object(map) => {
            if map.get("$anchor").and_then(Value::as_str) == Some(anchor) {
                return Some(root);
            }
            map.values().find_map(|value| find_anchor(value, anchor))
        }
        Value::Array(items) => items.iter().find_map(|value| find_anchor(value, anchor)),
        _ => None,
    }
}

/// Adds to `problems` each key of `output` that `input` lacks at the same
/// place, such as a default the reader wrote back.
fn added_keys(input: &Value, output: &Value, pointer: &str, problems: &mut Vec<String>) {
    match (input, output) {
        (Value::Object(input), Value::Object(output)) => {
            for (key, value) in output {
                let child = format!("{pointer}/{}", escape(key));
                match input.get(key) {
                    Some(original) => added_keys(original, value, &child, problems),
                    None => problems.push(format!(
                        "`{child}`: the reading writes {value} where the input has no key, so the reader fills in an absent value"
                    )),
                }
            }
        }
        (Value::Array(input), Value::Array(output)) => {
            for (index, (original, value)) in input.iter().zip(output).enumerate() {
                added_keys(original, value, &format!("{pointer}/{index}"), problems);
            }
        }
        _ => {}
    }
}

/// Adds `zz_probe: 1` to every object in `value`.
fn add_probe_field(value: &mut Value) {
    match value {
        Value::Object(map) => {
            map.values_mut().for_each(add_probe_field);
            map.insert("zz_probe".to_owned(), Value::from(1));
        }
        Value::Array(items) => items.iter_mut().for_each(add_probe_field),
        _ => {}
    }
}

/// Adds to `out` the pointer of each string `kind` in `value`.
fn find_kinds(value: &Value, pointer: &str, out: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            for (key, child) in map {
                let path = format!("{pointer}/{}", escape(key));
                if key == "kind" && child.is_string() {
                    out.push(path.clone());
                }
                find_kinds(child, &path, out);
            }
        }
        Value::Array(items) => {
            for (index, child) in items.iter().enumerate() {
                find_kinds(child, &format!("{pointer}/{index}"), out);
            }
        }
        _ => {}
    }
}
