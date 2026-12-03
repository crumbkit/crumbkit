//! The steps of `check_reader_fixture` after the schema and the fixture are
//! read: validation, the minimal copy, the round trip and the probes.

use crumbkit_client::{Answer, Data};
use serde::Serialize;
use serde_json::{Map, Value};

use super::Exempt;

/// The keys of a failure whose absence crumbkit defines as empty, because
/// crumbkit prints them only when they hold something.
const FAILURE_EMPTY_WHEN_ABSENT: [&str; 5] =
    ["causes", "fields", "labels", "related", "alternatives"];

/// Reports whether crumbkit defines the absence of the key at `pattern` as
/// empty: an envelope's `next`, or one of [`FAILURE_EMPTY_WHEN_ABSENT`] in
/// a failure document, in a batch's or prose result's `failures`, or in a
/// related failure at any depth.
pub(super) fn is_empty_when_absent(pattern: &str) -> bool {
    if pattern == "/next" {
        return true;
    }
    let mut rest = pattern.strip_prefix("/failures/*").unwrap_or(pattern);
    while let Some(inner) = rest.strip_prefix("/related/*") {
        rest = inner;
    }
    rest.strip_prefix('/')
        .is_some_and(|key| FAILURE_EMPTY_WHEN_ABSENT.contains(&key))
}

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
    /// Whether it sits under a `oneOf` or `anyOf` branch, which the minimal
    /// copy leaves whole.
    in_branch: bool,
    /// The property's schema, with its `$ref` followed.
    schema: Value,
}

/// What reading a document gave: the reading written back as JSON with its
/// unknown envelope keys, or the error.
type Reading = Result<(Value, Vec<String>), String>;

/// What a probe of steps 6 to 8 asks about a changed copy of the fixture.
struct Judge<'a> {
    /// The pinned schema.
    root: &'a Value,
    /// The reader's reading of the copy.
    read: &'a dyn Fn(&Value) -> Reading,
    /// Whether the copy validates against the pinned schema.
    valid: &'a dyn Fn(&Value) -> bool,
}

/// One probe of steps 6 to 8: given the fixture, a property and the judge,
/// the problem it finds.
type Probe = fn(&Value, &Property, &Judge<'_>) -> Option<String>;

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
    walk(schema, schema, document, "", false, &mut properties);
    let mut minimal = document.clone();
    for property in properties
        .iter()
        .rev()
        .filter(|property| !property.required && !property.in_branch)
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
    let valid = |value: &Value| validator.is_valid(value);
    let judge = Judge {
        root: schema,
        read: &read::<D>,
        valid: &valid,
    };
    for (step, probe) in steps {
        let problems: Vec<String> = probed
            .iter()
            .filter_map(|property| probe(document, property, &judge))
            .collect();
        if !problems.is_empty() {
            return prefixed(step, problems);
        }
    }
    prefixed(
        "step 9, new-field and new-kind probes",
        new_probes::<D>(schema, document, exempt),
    )
}

/// Prefixes each problem with its step.
fn prefixed(step: &str, problems: Vec<String>) -> Vec<String> {
    problems
        .into_iter()
        .map(|problem| format!("{step}: {problem}"))
        .collect()
}

/// Reports whether the probes leave the property with `pattern` alone: a
/// reader's exemption covers its pointer and every key below it.
fn is_exempt(pattern: &str, exempt: &[Exempt]) -> bool {
    exempt.iter().any(|exempt| {
        pattern
            .strip_prefix(exempt.pointer)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    }) || is_empty_when_absent(pattern)
}

/// Step 6 for one property: an optional property's deleted reading differs
/// from its zero reading. A key that its branch requires counts as optional
/// when the copy without it still validates against the pinned schema. When
/// such a key's own schema refuses the zero, the reading of the copy
/// without the key instead must write no key that the copy lacks and no
/// value where it holds `null`.
fn zero_probe(document: &Value, property: &Property, judge: &Judge<'_>) -> Option<String> {
    let read = judge.read;
    let deleted = changed(document, &property.pointer, None);
    if property.required && !(judge.valid)(&deleted) {
        return None;
    }
    let zero = zero_of(document.pointer(&property.pointer)?)?;
    // A key that only its branch requires, set to a zero its own schema
    // refuses, moves the value to another branch, whose reading the deleted
    // copy may share without any defaulting. The reading of the deleted
    // copy then must not write a key the copy lacks or a value where it
    // holds null.
    if property.required && !allows(judge.root, &property.schema, &zero) {
        let (written, _) = read(&deleted).ok()?;
        let mut problems = Vec::new();
        added_keys(&deleted, &written, "", &mut problems);
        return (!problems.is_empty()).then(|| {
            format!(
                "`{}`: with the key deleted, {}",
                property.pointer,
                problems.join("; ")
            )
        });
    }
    let zeroed = changed(document, &property.pointer, Some(zero.clone()));
    match (read(&deleted), read(&zeroed)) {
        (Ok(a), Ok(b)) if a == b => Some(format!(
            "`{}`: the reading with the key deleted equals the reading with {zero}, so the reader turns an absent value into {zero}",
            property.pointer
        )),
        _ => None,
    }
}

/// Step 7 for one property: a null the schema refuses does not read, and
/// where the property's own schema allows null, its null reading differs
/// from its deleted reading and from its zero reading. A null that the
/// property's schema forbids and the document still allows, because the
/// value then fits another `oneOf` or `anyOf` branch, is left alone.
fn null_probe(document: &Value, property: &Property, judge: &Judge<'_>) -> Option<String> {
    let read = judge.read;
    let current = document.pointer(&property.pointer)?;
    if current.is_null() {
        return None;
    }
    let copy = changed(document, &property.pointer, Some(Value::Null));
    let nulled = read(&copy);
    if property.forbids_null {
        return ((!(judge.valid)(&copy)) && nulled.is_ok()).then(|| {
            format!(
                "`{}`: the schema forbids null, and the reader reads a null",
                property.pointer
            )
        });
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

/// Step 8 for one property: deleting a required key is an error, unless
/// the copy without it still validates, because the value then fits
/// another `oneOf` or `anyOf` branch.
fn required_probe(document: &Value, property: &Property, judge: &Judge<'_>) -> Option<String> {
    if !property.required {
        return None;
    }
    let copy = changed(document, &property.pointer, None);
    if (judge.valid)(&copy) {
        return None;
    }
    (judge.read)(&copy).ok().map(|_| {
        format!(
            "`{}`: the schema requires the key, and the reader reads the document without it",
            property.pointer
        )
    })
}

/// Step 9: an added field and an unknown kind read.
fn new_probes<D>(schema: &Value, document: &Value, exempt: &[Exempt]) -> Vec<String>
where
    D: Data + Serialize,
    D::Extras: Serialize,
{
    let mut problems = Vec::new();
    let mut widened = document.clone();
    add_probe_field(schema, Some(schema), &mut widened);
    if let Err(error) = read::<D>(&widened) {
        problems.push(format!(
            "the fixture with `zz_probe: 1` in every object whose schema allows more keys does not read: {error}"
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
/// describes, and walks into each one. At a node with `oneOf` or `anyOf`
/// it also walks the branch that `instance` fits, and marks what it finds
/// there as in a branch, because a key that one branch makes optional
/// another may require. A node's own `properties` beside the branches, as
/// a row that flattens a tagged enum has, are walked as usual.
fn walk(
    root: &Value,
    node: &Value,
    instance: &Value,
    pointer: &str,
    in_branch: bool,
    out: &mut Vec<Property>,
) {
    let node = resolve(root, node);
    if let Some(branch) = branch(root, node, instance) {
        walk(root, branch, instance, pointer, true, out);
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
                    in_branch,
                    schema: sub.clone(),
                });
                walk(root, sub, value, &child, in_branch, out);
            }
        }
        Value::Array(items) => {
            if let Some(item) = node.get("items") {
                for (index, value) in items.iter().enumerate() {
                    let child = format!("{pointer}/{index}");
                    walk(root, item, value, &child, in_branch, out);
                }
            }
        }
        _ => {}
    }
}

/// Returns the first `oneOf` or `anyOf` branch of `node` that `instance`
/// fits, as [`fits`] judges.
fn branch<'a>(root: &'a Value, node: &'a Value, instance: &Value) -> Option<&'a Value> {
    node.get("oneOf")
        .or_else(|| node.get("anyOf"))
        .and_then(Value::as_array)?
        .iter()
        .find(|branch| fits(root, branch, instance))
}

/// Reports whether `instance` fits `node` by the keywords that tell
/// branches apart: `const`, `enum`, `type`, `required`, a closed object's
/// keys, and the `const` or `enum` of each property. It checks nothing
/// else, so it can pick a branch that full validation would refuse.
fn fits(root: &Value, node: &Value, instance: &Value) -> bool {
    let node = resolve(root, node);
    if let Some(constant) = node.get("const") {
        return constant == instance;
    }
    if let Some(Value::Array(values)) = node.get("enum") {
        return values.contains(instance);
    }
    if let Some(kind) = node.get("type")
        && !allows_type(kind, instance)
    {
        return false;
    }
    let Value::Object(fields) = instance else {
        return true;
    };
    let properties = node.get("properties").and_then(Value::as_object);
    let required = node.get("required").and_then(Value::as_array);
    if required.is_some_and(|names| {
        names
            .iter()
            .filter_map(Value::as_str)
            .any(|name| !fields.contains_key(name))
    }) {
        return false;
    }
    if node.get("additionalProperties") == Some(&Value::Bool(false))
        && fields
            .keys()
            .any(|key| !properties.is_some_and(|known| known.contains_key(key)))
    {
        return false;
    }
    fields.iter().all(|(key, value)| {
        let Some(sub) = properties.and_then(|known| known.get(key)) else {
            return true;
        };
        let sub = resolve(root, sub);
        if sub.get("const").is_none() && sub.get("enum").is_none() {
            return true;
        }
        fits(root, sub, value)
    })
}

/// Reports whether the schema `type` keyword `kind` allows `instance`.
fn allows_type(kind: &Value, instance: &Value) -> bool {
    let allows = |name: &str| match instance {
        Value::Null => name == "null",
        Value::Bool(_) => name == "boolean",
        Value::Number(number) => name == "number" || (name == "integer" && !number.is_f64()),
        Value::String(_) => name == "string",
        Value::Array(_) => name == "array",
        Value::Object(_) => name == "object",
    };
    match kind {
        Value::String(name) => allows(name),
        Value::Array(names) => names.iter().filter_map(Value::as_str).any(allows),
        _ => true,
    }
}

/// Reports whether the schema `node`, a part of `root`, allows `value`. A
/// node that does not compile on its own, such as one that names an
/// `$anchor` elsewhere in `root`, allows every value.
fn allows(root: &Value, node: &Value, value: &Value) -> bool {
    let mut alone = node.clone();
    if let Value::Object(map) = &mut alone {
        for key in ["$defs", "definitions"] {
            if let Some(defs) = root.get(key) {
                map.entry(key).or_insert_with(|| defs.clone());
            }
        }
    }
    jsonschema::validator_for(&alone).map_or(true, |validator| validator.is_valid(value))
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
/// place, such as a default the reader wrote back, and each place where
/// `input` holds `null` and `output` a value, such as a null read as 0.
fn added_keys(input: &Value, output: &Value, pointer: &str, problems: &mut Vec<String>) {
    match (input, output) {
        (Value::Null, Value::Null) => {}
        (Value::Null, value) => problems.push(format!(
            "`{pointer}`: the reading writes {value} where the input holds null, so the reader fills in a null value"
        )),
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

/// Adds `zz_probe: 1` to every object in `value` whose schema `node` allows
/// more keys. An object whose node or fitting `oneOf` or `anyOf` branch
/// sets `additionalProperties: false`, such as an envelope's `cut` or a
/// `next` step, gets none, because the producer promises no new key there.
/// An object that no node describes gets one.
fn add_probe_field(root: &Value, node: Option<&Value>, value: &mut Value) {
    let node = node.map(|node| resolve(root, node));
    let chosen = node.and_then(|node| branch(root, node, value));
    let nodes: Vec<&Value> = node.into_iter().chain(chosen).collect();
    match value {
        Value::Object(map) => {
            for (key, child) in map.iter_mut() {
                let sub = nodes.iter().find_map(|node| {
                    node.get("properties")
                        .and_then(Value::as_object)
                        .and_then(|known| known.get(key))
                });
                add_probe_field(root, sub, child);
            }
            let closed = nodes
                .iter()
                .any(|node| node.get("additionalProperties") == Some(&Value::Bool(false)));
            if !closed {
                map.insert("zz_probe".to_owned(), Value::from(1));
            }
        }
        Value::Array(items) => {
            let item = nodes.iter().find_map(|node| node.get("items"));
            for child in items {
                add_probe_field(root, item, child);
            }
        }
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
