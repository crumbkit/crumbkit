//! The released shape check, which holds each document that a tool prints to
//! the schema that the tool's last release published under the same id.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use clap::Command;
use crumbkit::Tool;
use crumbkit::schemas::Served;
use serde_json::Value;

use self::breaks::{Agreed, Break, Change};
use self::shape::{Pair, differences, edits, patched};
use crate::goldens::write_golden;
use crate::schemas::{FULL_DIR, golden_text};
use crate::tree;

mod breaks;
mod shape;
#[cfg(test)]
mod tests;

/// The environment variable that writes the frozen copies.
const VARIABLE: &str = "RELEASED_SHAPES";

/// Checks that each JSON document that the tool `command` prints keeps the
/// shape that the tool's last release published under the document's id, and
/// panics, as a failed test assertion does, naming every problem it finds
/// (KIT-4).
///
/// `dir`, such as `tests/released`, holds a frozen copy of the JSON Schema of
/// each released document, and its folder `full` holds the frozen copies of
/// the full forms (ADR-0281). A copy is named as
/// [`check_schema_goldens`](crate::check_schema_goldens) names the golden
/// file, such as `shelf-books-list-v1.json` for `shelf/books-list/v1`.
/// `breaks`, such as `tests/released-breaks.json`, lists the agreed breaks
/// and the ids that no release holds yet, and may be missing. Relative paths
/// start in the package that runs the test.
///
/// Under one id a document may gain an optional field. The check ignores
/// titles, descriptions, examples, comments and the order of lists that are
/// sets, and follows each `$ref`, so renaming a definition is no change. It
/// finds:
///
/// - any other change to a schema, such as a field that is removed, renamed,
///   retyped, newly required or no longer required, or a changed enum or
///   limit;
/// - a new field in an object that refuses unknown fields, and a new field
///   anywhere in a document whose root object has
///   `additionalProperties: false`, which serde's `deny_unknown_fields`
///   writes, because its older readers refuse the document;
/// - a document with neither a frozen copy nor a place in `unreleased`;
/// - an entry of `breaks` without a date, a reason, a released document or a
///   change, an edit that does not apply, and an edit that the check passes
///   without;
/// - an id in `unreleased` that the tool does not print or a release holds.
///
/// A new field of the full form may be required, because `--json --full`
/// prints every field. A full form without a frozen copy is not compared. A
/// document that no longer has a full form is compared with the frozen copy
/// of it.
///
/// A document that crumbkit declares, such as `shelf/failure/v1`, is compared
/// only when it has a frozen copy. A frozen copy of a document that the tool
/// no longer prints stays, so a later document cannot take its id with
/// another shape.
///
/// ```no_run
/// use clap::Command;
/// use crumbkit::Tool;
///
/// let shelf = Command::new("shelf");
///
/// crumbkit_test::check_released_shapes(
///     &shelf,
///     &Tool::new(),
///     "tests/released",
///     "tests/released-breaks.json",
/// );
/// ```
///
/// # The ignore file
///
/// Each entry of `breaks` gives edits of the frozen copies as `add`,
/// `remove` and `replace` operations of a JSON Patch. The check compares the
/// edited copy, so an entry admits its edits and nothing else.
///
/// ```json
/// {
///   "unreleased": ["shelf/authors-list/v1"],
///   "breaks": [
///     {
///       "date": "2026-12-23",
///       "documents": ["shelf/books-list/v1"],
///       "reason": "No reader used the limit.",
///       "changes": [{ "op": "remove", "path": "/$defs/Book/properties/pages/maximum" }],
///       "full_changes": [{ "op": "remove", "path": "/$defs/Book/properties/pages/maximum" }]
///     }
///   ]
/// }
/// ```
///
/// # Freezing the shapes of a release
///
/// `RELEASED_SHAPES=freeze` in the environment writes the frozen copies, in
/// the last commit before the release's tag. It writes the current schema of
/// each document that has a frozen copy or a place in `unreleased`, and
/// empties `breaks` and `unreleased`. It writes nothing while the check finds
/// a problem. The check never reads `SNAPSHOTS`, so
/// `SNAPSHOTS=overwrite` leaves the frozen copies alone.
///
/// # Panics
///
/// Panics when a document, a frozen copy or `breaks` breaks a rule above,
/// when `RELEASED_SHAPES` has another value than `freeze`, or when a file
/// cannot be written. Each problem in the message starts on a new line, and
/// the problem of a changed shape ends with the entry that would admit it.
pub fn check_released_shapes(
    command: &Command,
    tool: &Tool,
    dir: impl AsRef<Path>,
    breaks: impl AsRef<Path>,
) {
    #[expect(
        clippy::disallowed_methods,
        reason = "the released shape check owns RELEASED_SHAPES, which turns on its writes"
    )]
    let mode = std::env::var_os(VARIABLE).unwrap_or_default();
    assert!(
        mode.is_empty() || mode == "freeze",
        "{VARIABLE} is `{}`, and `freeze` is the only value it takes",
        mode.display()
    );
    let files = Files {
        dir: dir.as_ref(),
        breaks: breaks.as_ref(),
    };
    check(&tree::expanded(command), tool, files, !mode.is_empty());
}

/// Where a tool keeps its frozen copies.
#[derive(Clone, Copy)]
struct Files<'a> {
    /// The directory of the frozen copies.
    dir: &'a Path,
    /// The file that lists the agreed breaks.
    breaks: &'a Path,
}

/// The two forms of one document's schema.
struct Forms {
    /// The schema of the document that `--json` prints.
    base: Value,
    /// The schema of the document that `--json --full` prints, when it
    /// differs.
    full: Option<Value>,
}

impl Forms {
    /// Returns the forms that `served` has now.
    fn now(served: &Served) -> Self {
        Self {
            base: served.schema().into(),
            full: served.full_schema().map(Into::into),
        }
    }

    /// Reads the frozen copies named `name`, or returns `None` when the
    /// document has none.
    fn frozen(dir: &Path, name: &str) -> Result<Option<Self>, String> {
        let Some(base) = read(&dir.join(name))? else {
            return Ok(None);
        };
        let full = read(&dir.join(FULL_DIR).join(name))?;
        Ok(Some(Self { base, full }))
    }
}

/// Reads the schema in `file`, or returns `None` when the file does not
/// exist.
fn read(file: &Path) -> Result<Option<Value>, String> {
    let problem = |error: &dyn std::fmt::Display| {
        format!(
            "the frozen copy `{}` cannot be read: {error}",
            file.display()
        )
    };
    match fs::read(file) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|error| problem(&error)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(problem(&error)),
    }
}

/// Runs [`check_released_shapes`], and freezes the current shapes when
/// `freeze` is set, so a test chooses that without setting `RELEASED_SHAPES`.
fn check(command: &Command, tool: &Tool, files: Files<'_>, freeze: bool) {
    let mut problems = Vec::new();
    let agreed = Agreed::read(files.breaks).unwrap_or_else(|problem| {
        problems.push(problem);
        Agreed::default()
    });
    for entry in &agreed.breaks {
        let gaps = entry.gaps();
        problems.extend(gaps.iter().map(|gap| format!("{} {gap}", entry.name())));
    }
    let mut names = BTreeSet::new();
    let mut released = BTreeSet::new();
    let mut unreleased = BTreeSet::new();
    let mut shapes = Vec::new();
    for served in crumbkit::schemas::documents(command, tool) {
        let id = served.id();
        let name = format!("{}.json", id.replace('/', "-"));
        // `check_schema_goldens` reports two documents with one file name.
        if !names.insert(name.clone()) {
            continue;
        }
        let now = Forms::now(&served);
        match Forms::frozen(files.dir, &name) {
            Err(problem) => {
                problems.push(format!("{id}: {problem}"));
                continue;
            }
            Ok(Some(frozen)) => {
                compare(&served, &frozen, &now, &agreed, files, &mut problems);
                released.insert(id);
            }
            Ok(None) if agreed.unreleased.contains(&id) => {
                unreleased.insert(id);
            }
            Ok(None) if served.document().component() == "crumbkit" => continue,
            Ok(None) => {
                problems.push(format!(
                    "{id}: the document has no frozen copy at `{}`. If no release holds it, add \"{id}\" to `unreleased` in `{}`. Otherwise restore the copy from the last release",
                    files.dir.join(&name).display(),
                    files.breaks.display()
                ));
                continue;
            }
        }
        shapes.push((name, served));
    }
    for id in &agreed.unreleased {
        if !unreleased.contains(id) {
            let why = if released.contains(id) {
                "which has a frozen copy"
            } else {
                "which the tool does not print"
            };
            problems.push(format!(
                "`unreleased` in `{}` lists {id}, {why}, so remove it",
                files.breaks.display()
            ));
        }
    }
    for entry in &agreed.breaks {
        for id in entry.documents.iter().filter(|id| !released.contains(*id)) {
            problems.push(format!(
                "{} names {id}, which is not a released document that the tool prints",
                entry.name()
            ));
        }
    }
    if freeze && problems.is_empty() {
        write(files, &shapes, &mut problems);
    }
    tree::report("released shape rules", &problems);
}

/// Adds a problem to `problems` when `now` breaks the shapes of `frozen`, the
/// frozen copies of the document `served`, and one for each edit of `agreed`
/// that does not apply to them or that the document does not need.
fn compare(
    served: &Served,
    frozen: &Forms,
    now: &Forms,
    agreed: &Agreed,
    files: Files<'_>,
    problems: &mut Vec<String>,
) {
    let id = served.id();
    let mut places = String::new();
    let mut entry = Some(Break {
        date: "YYYY-MM-DD".to_owned(),
        documents: vec![id.clone()],
        reason: String::new(),
        changes: Vec::new(),
        full_changes: Vec::new(),
    });
    // A document that lost its full form prints its one form with `--full`.
    let now_full = now.full.as_ref().unwrap_or(&now.base);
    for (frozen, current, full) in [
        (Some(&frozen.base), &now.base, false),
        (frozen.full.as_ref(), now_full, true),
    ] {
        let form = if full { "the full form of " } else { "" };
        let agreed: Vec<(&Break, &Change)> = agreed
            .breaks
            .iter()
            .filter(|entry| entry.documents.contains(&id))
            .flat_map(|entry| entry.edits(full).iter().map(move |edit| (entry, edit)))
            .collect();
        let mut made = frozen.cloned().unwrap_or_default();
        let mut applied = Vec::new();
        for (entry, edit) in agreed {
            if edit.apply(&mut made).is_ok() {
                applied.push((entry, edit));
            } else {
                problems.push(format!(
                    "{id}: {} has an edit, `{} {}`, that does not apply to the frozen copy of {form}the document",
                    entry.name(),
                    edit.op(),
                    edit.path()
                ));
            }
        }
        if frozen.is_none() {
            continue;
        }
        let pair = Pair {
            frozen: &made,
            current,
            full,
        };
        let found = differences(pair);
        for (index, (entry, edit)) in applied.iter().enumerate() {
            let others = applied
                .iter()
                .enumerate()
                .filter(|(other, _)| *other != index)
                .map(|(_, (_, edit))| *edit);
            let stale = frozen
                .and_then(|frozen| patched(frozen, others))
                .is_some_and(|frozen| {
                    let frozen = &frozen;
                    differences(Pair { frozen, ..pair }) == found
                });
            if stale {
                problems.push(format!(
                    "{id}: {} has an edit, `{} {}`, that {form}the document passes without, so remove it",
                    entry.name(),
                    edit.op(),
                    edit.path()
                ));
            }
        }
        for (path, value) in &found {
            let change = match (made.pointer(path), value) {
                (None, _) => "is added",
                (_, None) => "is removed",
                _ => "changes",
            };
            // Writing to a `String` cannot fail.
            let _ = writeln!(
                places,
                "  `{path}` {change}{}",
                if full { " in the full form" } else { "" }
            );
        }
        entry = entry.zip(edits(pair)).map(|(mut entry, edits)| {
            *entry.edits_mut(full) = edits;
            entry
        });
    }
    if places.is_empty() {
        return;
    }
    let version = served.document().version();
    let next = id.strip_suffix(&version.to_string()).unwrap_or(&id);
    let breaks = files.breaks.display();
    let agree = match entry.map(|entry| serde_json::to_string_pretty(&entry)) {
        Some(Ok(entry)) => format!(
            "To agree to the break, add this entry to `breaks` in `{breaks}` with its date and reason:\n{entry}"
        ),
        _ => format!(
            "To agree to the break, write its entry in `breaks` in `{breaks}` by hand, because the places above share a definition that now has several shapes."
        ),
    };
    problems.push(format!(
        "{id}: the document breaks the shape that its last release published:\n{places}Restore the released shape, or publish the new one as `{next}{}`. {agree}",
        version + 1
    ));
}

/// Writes the frozen copies of the documents `shapes`, each with its file
/// name, and empties the ignore file when there is one. A copy has the text
/// of its golden file, whose keywords have schemars' order.
fn write(files: Files<'_>, shapes: &[(String, Served)], problems: &mut Vec<String>) {
    let mut texts = Vec::new();
    for (name, served) in shapes {
        let full = files.dir.join(FULL_DIR).join(name);
        texts.push((files.dir.join(name), golden_text(&served.schema())));
        match served.full_schema() {
            Some(schema) => texts.push((full, golden_text(&schema))),
            None if full.exists() => {
                #[expect(
                    clippy::disallowed_methods,
                    reason = "the released shape check owns its directory, and a freeze deletes the copy of a full form that the document no longer has"
                )]
                let removed = fs::remove_file(&full);
                if let Err(error) = removed {
                    problems.push(format!("`{}` cannot be deleted: {error}", full.display()));
                }
            }
            None => {}
        }
    }
    if files.breaks.exists() {
        texts.push((files.breaks.to_owned(), golden_text(&Agreed::default())));
    }
    for (file, text) in texts {
        if fs::read(&file).is_ok_and(|current| current == text.as_bytes()) {
            continue;
        }
        if let Err(problem) = write_golden(&file, text.as_bytes()) {
            problems.push(problem);
        }
    }
}
