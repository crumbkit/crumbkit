//! The comparison of a document's schema with the schema that a release
//! published under the same id.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value};

use super::breaks::Change;

/// The keywords that describe a value to a person and change no shape.
const ANNOTATIONS: [&str; 4] = ["title", "description", "examples", "$comment"];

/// The keywords that can refuse a property which `properties` does not name.
const CLOSING: [&str; 4] = [
    "additionalProperties",
    "unevaluatedProperties",
    "patternProperties",
    "propertyNames",
];

/// How many times [`edits`] compares and edits before it gives up. Each
/// round after the first adds only the definitions and lists that the round
/// before it made reachable.
const ROUNDS: usize = 8;

/// Two schemas of one document, compared in one form.
#[derive(Clone, Copy)]
pub(super) struct Pair<'a> {
    /// The schema that a release published, or a copy of it with the agreed
    /// breaks made.
    pub(super) frozen: &'a Value,
    /// The schema that the tool serves now.
    pub(super) current: &'a Value,
    /// Whether both describe the document of `--json --full`, which prints
    /// every field, so a new field may be required (ADR-0281).
    pub(super) full: bool,
}

/// Where a schema breaks its released shape: a JSON pointer into the frozen
/// copy, with the value that the current schema has there, or `None` when it
/// has none.
pub(super) type Differences<'a> = BTreeMap<String, Option<&'a Value>>;

/// Returns each place where `pair.current` breaks the shape of
/// `pair.frozen`, which is every change except a new optional property.
///
/// It ignores annotations and the order of a list that is a set, and it
/// follows each `$ref`, so a renamed definition is no change.
///
/// RUST-10: the comparison treats a keyword that [`Walk::keyword`] does not
/// name as opaque, so any change to its value is a break, and a change
/// that admits the same values in other words is a break too. No published
/// crate compares two JSON Schemas under KIT-4's rule.
pub(super) fn differences(pair: Pair<'_>) -> Differences<'_> {
    let Pair {
        frozen,
        current,
        full,
    } = pair;
    let mut walk = Walk {
        frozen,
        current,
        full,
        closed_below: refuses_unknown_fields(frozen),
        seen: BTreeSet::new(),
        found: BTreeMap::new(),
    };
    walk.schema(frozen, current, "", false);
    walk.found
}

/// Returns whether the root object of the schema `root` refuses a field that
/// it does not name. The root of a file format's schema is a reference to
/// the definition of the file's type.
fn refuses_unknown_fields(root: &Value) -> bool {
    let mut seen = BTreeSet::new();
    let mut schema = root;
    loop {
        let refuses = ["additionalProperties", "unevaluatedProperties"]
            .iter()
            .any(|word| schema.get(word) == Some(&Value::Bool(false)));
        if refuses {
            return true;
        }
        let Some(reference) = schema.get("$ref").and_then(Value::as_str) else {
            return false;
        };
        match definition(root, reference) {
            Some((at, next)) if seen.insert(at.clone()) => schema = next,
            _ => return false,
        }
    }
}

/// Returns the fewest edits of `pair.frozen` that leave no difference, or
/// `None` when the edits of the places that [`differences`] names cannot
/// reach that, as when one definition splits into two.
pub(super) fn edits(pair: Pair<'_>) -> Option<Vec<Change>> {
    let mut patched = pair.frozen.clone();
    let mut edits = Vec::new();
    for _ in 0..ROUNDS {
        let frozen = &patched;
        let mut round = Vec::new();
        for (path, now) in differences(Pair { frozen, ..pair }) {
            // Only `$defs` can be missing above a place that is added.
            if let Some((parent, _)) = path.rsplit_once('/')
                && frozen.pointer(parent).is_none()
            {
                round.push(Change::Add {
                    path: parent.to_owned(),
                    value: Value::Object(Map::new()),
                });
            }
            round.push(match (frozen.pointer(&path), now.cloned()) {
                (Some(_), Some(value)) => Change::Replace { path, value },
                (None, Some(value)) => Change::Add { path, value },
                (_, None) => Change::Remove { path },
            });
        }
        if round.is_empty() {
            return Some(needed(pair, edits));
        }
        for edit in round {
            edit.apply(&mut patched).ok()?;
            edits.push(edit);
        }
    }
    None
}

/// Returns `edits`, which leave no difference in `pair`, without each edit
/// that the others make unnecessary.
fn needed(pair: Pair<'_>, mut edits: Vec<Change>) -> Vec<Change> {
    let mut index = 0;
    while index < edits.len() {
        let edit = edits.remove(index);
        let clean = patched(pair.frozen, &edits).is_some_and(|frozen| {
            let frozen = &frozen;
            differences(Pair { frozen, ..pair }).is_empty()
        });
        if !clean {
            edits.insert(index, edit);
            index += 1;
        }
    }
    edits
}

/// Returns `frozen` with `changes` made in order, or `None` when one of
/// them does not apply.
pub(super) fn patched<'c>(
    frozen: &Value,
    changes: impl IntoIterator<Item = &'c Change>,
) -> Option<Value> {
    let mut frozen = frozen.clone();
    for change in changes {
        change.apply(&mut frozen).ok()?;
    }
    Some(frozen)
}

/// Returns the definition of `root` that `reference`, such as
/// `#/$defs/Book`, names, with its JSON pointer. schemars percent-encodes the
/// characters of a definition's name that a URI fragment cannot hold.
fn definition<'a>(root: &'a Value, reference: &str) -> Option<(String, &'a Value)> {
    let pointer = percent_decoded(reference.strip_prefix('#')?)?;
    let value = root.pointer(&pointer)?;
    Some((pointer, value))
}

/// Returns `text` with each `%` and its two hex digits as the byte they
/// encode, or `None` when the result is not UTF-8.
fn percent_decoded(text: &str) -> Option<String> {
    let mut parts = text.split('%');
    let mut bytes = parts.next()?.as_bytes().to_vec();
    for part in parts {
        let byte = part
            .get(..2)
            .and_then(|digits| u8::from_str_radix(digits, 16).ok());
        if let Some(byte) = byte {
            bytes.push(byte);
            bytes.extend(&part.as_bytes()[2..]);
        } else {
            bytes.push(b'%');
            bytes.extend(part.as_bytes());
        }
    }
    String::from_utf8(bytes).ok()
}

/// Returns `name` as one segment of a JSON pointer.
fn segment(name: &str) -> String {
    name.replace('~', "~0").replace('/', "~1")
}

/// Returns the values of a keyword that holds one value or a list.
fn values(value: Option<&Value>) -> &[Value] {
    match value {
        Some(Value::Array(values)) => values,
        Some(value) => std::slice::from_ref(value),
        None => &[],
    }
}

/// Returns whether two lists hold the same values in any order.
fn same_set(old: Option<&Value>, new: Option<&Value>) -> bool {
    let (old, new) = (values(old), values(new));
    old.iter().all(|value| new.contains(value)) && new.iter().all(|value| old.contains(value))
}

/// Returns whether `schema` admits any value, so it closes no object.
fn admits_any(schema: &Value) -> bool {
    *schema == Value::Bool(true) || schema.as_object().is_some_and(Map::is_empty)
}

/// One walk over two schemas.
struct Walk<'a> {
    /// The root of the frozen schema, where its references start.
    frozen: &'a Value,
    /// The root of the current schema, where its references start.
    current: &'a Value,
    /// Whether a new field may be required, as [`Pair::full`] says.
    full: bool,
    /// Whether every object that the walk meets refuses a new property.
    closed_below: bool,
    /// The pairs of references that the walk has followed, with whether the
    /// place that named them was closed and whether every object below was.
    seen: BTreeSet<(&'a str, &'a str, bool, bool)>,
    /// The differences found so far.
    found: Differences<'a>,
}

impl<'a> Walk<'a> {
    /// Compares the schemas `old` and `new` at the pointer `at`. `closed`
    /// says that a keyword beside the reference or list that holds them
    /// already refuses a new property.
    fn schema(&mut self, old: &'a Value, new: &'a Value, at: &str, closed: bool) {
        let (Value::Object(old_words), Value::Object(new_words)) = (old, new) else {
            if old != new {
                self.found.insert(at.to_owned(), Some(new));
            }
            return;
        };
        let closed = closed
            || self.closed_below
            || CLOSING
                .iter()
                .any(|word| old_words.get(*word).is_some_and(|value| !admits_any(value)));
        let words: BTreeSet<&str> = old_words
            .keys()
            .chain(new_words.keys())
            .map(String::as_str)
            .filter(|word| !ANNOTATIONS.contains(word) && *word != "$defs")
            .collect();
        for word in words {
            self.keyword(word, old_words, new_words, &format!("{at}/{word}"), closed);
        }
    }

    /// Compares the keyword `word` of the schemas `old` and `new`, at the
    /// pointer `at` of the keyword.
    fn keyword(
        &mut self,
        word: &str,
        old: &'a Map<String, Value>,
        new: &'a Map<String, Value>,
        at: &str,
        closed: bool,
    ) {
        match (word, old.get(word), new.get(word)) {
            ("$ref", Some(Value::String(old)), Some(Value::String(new))) => {
                self.reference(old, new, at, closed);
            }
            ("properties", listed, Some(Value::Object(new)))
                if listed.is_some() || old.get("type") == Some(&"object".into()) =>
            {
                self.properties(listed.and_then(Value::as_object), new, at, closed);
            }
            ("required", names, now) => {
                let same = if self.full {
                    let known = old.get("properties");
                    let is_new = |name: &Value| {
                        let name = name.as_str().unwrap_or_default();
                        known.is_none_or(|known| known.get(name).is_none())
                    };
                    let (names, now) = (values(names), values(now));
                    names.iter().all(|name| now.contains(name))
                        && now.iter().all(|name| names.contains(name) || is_new(name))
                } else {
                    same_set(names, now)
                };
                if !same {
                    self.found.insert(at.to_owned(), now);
                }
            }
            ("type" | "enum", Some(old), Some(now)) if same_set(Some(old), Some(now)) => {}
            ("const" | "default", Some(old), Some(now)) if old == now => {}
            ("anyOf" | "oneOf" | "allOf", Some(Value::Array(old)), Some(Value::Array(new)))
                if old.len() == new.len() =>
            {
                self.arms(old, new, at, closed);
            }
            ("prefixItems", Some(Value::Array(old)), Some(Value::Array(new)))
                if old.len() == new.len() =>
            {
                for (index, (old, new)) in old.iter().zip(new).enumerate() {
                    self.schema(old, new, &format!("{at}/{index}"), false);
                }
            }
            ("patternProperties", Some(Value::Object(old)), Some(Value::Object(new)))
                if old.keys().eq(new.keys()) =>
            {
                for ((pattern, old), new) in old.iter().zip(new.values()) {
                    self.schema(old, new, &format!("{at}/{}", segment(pattern)), false);
                }
            }
            ("items" | "additionalProperties" | "propertyNames", Some(old), Some(new)) => {
                self.schema(old, new, at, false);
            }
            (_, Some(old), Some(now)) if old == now => {
                // Below a keyword such as `not`, a new property can refuse a
                // value that the released schema admits.
                let closed_below = std::mem::replace(&mut self.closed_below, true);
                self.references_in(old, at);
                self.closed_below = closed_below;
            }
            (_, _, now) => {
                self.found.insert(at.to_owned(), now);
            }
        }
    }

    /// Compares the properties `old`, or none, with the properties `new`.
    fn properties(
        &mut self,
        old: Option<&'a Map<String, Value>>,
        new: &'a Map<String, Value>,
        at: &str,
        closed: bool,
    ) {
        for (name, old) in old.into_iter().flatten() {
            let at = format!("{at}/{}", segment(name));
            match new.get(name) {
                Some(new) => self.schema(old, new, &at, false),
                None => {
                    self.found.insert(at, None);
                }
            }
        }
        if closed {
            let is_new = |name: &&String| old.is_none_or(|old| !old.contains_key(*name));
            for name in new.keys().filter(is_new) {
                self.found
                    .insert(format!("{at}/{}", segment(name)), new.get(name));
            }
        }
    }

    /// Compares the schemas of an `anyOf`, `oneOf` or `allOf`. Schemas with
    /// equal text pair first, so a new order is no change, and the rest pair
    /// in their order.
    fn arms(&mut self, old: &'a [Value], new: &'a [Value], at: &str, closed: bool) {
        let mut rest: Vec<&Value> = new.iter().collect();
        let mut changed = Vec::new();
        for (index, arm) in old.iter().enumerate() {
            let at = format!("{at}/{index}");
            match rest.iter().position(|other| *other == arm) {
                Some(found) => self.schema(arm, rest.remove(found), &at, closed),
                None => changed.push((at, arm)),
            }
        }
        for ((at, arm), other) in changed.into_iter().zip(rest) {
            self.schema(arm, other, &at, closed);
        }
    }

    /// Compares the definitions that the references `old` and `new` name.
    fn reference(&mut self, old: &'a str, new: &'a str, at: &str, closed: bool) {
        // An anchor such as `#related` names a place that the walk compares
        // where it sits.
        if old == new && !old.starts_with("#/") {
            return;
        }
        if !self.seen.insert((old, new, closed, self.closed_below)) {
            return;
        }
        match (definition(self.frozen, old), definition(self.current, new)) {
            (Some((at, old)), Some((_, new))) => self.schema(old, new, &at, closed),
            // An agreed break added the reference before its definition.
            (None, Some((at, new_definition))) if old == new => {
                self.found.insert(at, Some(new_definition));
            }
            (_, now) => {
                self.found.insert(at.to_owned(), now.map(|(_, now)| now));
            }
        }
    }

    /// Compares each definition that `value`, which did not change, names.
    fn references_in(&mut self, value: &'a Value, at: &str) {
        match value {
            Value::Object(words) => {
                for (word, value) in words {
                    match value {
                        Value::String(name) if word == "$ref" => {
                            self.reference(name, name, at, true);
                        }
                        _ => self.references_in(value, at),
                    }
                }
            }
            Value::Array(values) => {
                for value in values {
                    self.references_in(value, at);
                }
            }
            _ => {}
        }
    }
}
