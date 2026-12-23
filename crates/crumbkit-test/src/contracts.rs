//! Checks of a reader of another tool's documents against the producer's
//! schema, pinned at the producer's version (ADR-0264).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crumbkit_client::Data;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use snapbox::Assert;
use snapbox::assert::{Action, DEFAULT_ACTION_ENV};

use crate::goldens::write_golden;

mod probes;
#[cfg(test)]
mod tests;

/// The environment variable that names the producer's binary, which
/// `SNAPSHOTS=overwrite` asks for each pinned schema.
pub const PRODUCER_VARIABLE: &str = "CRUMBKIT_PRODUCER";

/// A directory of producer schemas, copied from one version of the producer.
///
/// The directory holds a `PIN` file and one file per document id. `PIN` is a
/// JSON object that names the producer's `tool`, its `version` as its
/// `--version` prints it, and the `commit` it was built from:
///
/// ```json
/// {"tool": "board", "version": "0.12.0", "commit": "52f83fc6d"}
/// ```
///
/// Each schema file is named `<component>-<name>-v<version>.json`, such as
/// `board-query-report-v2.json` or `board-failure-v1.json`, and holds `data[0].schema` of
/// `<tool> schemas show <id> --json`. With `SNAPSHOTS=overwrite` and
/// [`PRODUCER_VARIABLE`] naming the producer's binary,
/// [`check_reader_fixture`] writes the file again from that binary, once the
/// binary's `--version` output holds the pinned version.
#[derive(Clone, Debug)]
pub struct Pinned {
    /// The directory.
    dir: PathBuf,
    /// The pin, or the problem that reading `PIN` met.
    pin: Result<Pin, String>,
}

/// The producer a [`Pinned`] directory was copied from.
#[derive(Clone, Debug, serde::Deserialize)]
struct Pin {
    /// The producer's name, such as `board`.
    tool: String,
    /// The producer's version, as its `--version` prints it.
    version: String,
    /// The commit the producer was built from.
    commit: String,
}

impl Pinned {
    /// Returns the pinned schemas in `dir`. A missing or unreadable `PIN`
    /// fails each check that uses them.
    pub fn open(dir: impl AsRef<Path>) -> Self {
        let dir = dir.as_ref().to_path_buf();
        let file = dir.join("PIN");
        let pin = fs::read_to_string(&file)
            .map_err(|error| format!("the pin file `{}` cannot be read: {error}", file.display()))
            .and_then(|text| {
                serde_json::from_str(&text).map_err(|error| {
                    format!(
                        "the pin file `{}` is not an object with tool, version and commit: {error}",
                        file.display()
                    )
                })
            });
        Self { dir, pin }
    }

    /// Returns the producer's name, version and commit, or `None` when
    /// `PIN` does not read.
    #[must_use]
    pub fn producer(&self) -> Option<(&str, &str, &str)> {
        self.pin
            .as_ref()
            .ok()
            .map(|pin| (pin.tool.as_str(), pin.version.as_str(), pin.commit.as_str()))
    }

    /// Returns the path of the schema of `id`, such as `board/failure/v1`.
    fn file(&self, id: &str) -> PathBuf {
        self.dir.join(format!("{}.json", id.replace('/', "-")))
    }

    /// Returns the pinned schema of `id`.
    fn schema(&self, id: &str) -> Result<Value, String> {
        self.pin.as_ref().map_err(Clone::clone)?;
        let file = self.file(id);
        let text = fs::read_to_string(&file).map_err(|error| {
            format!(
                "the pinned schema of {id} at `{}` cannot be read: {error}",
                file.display()
            )
        })?;
        serde_json::from_str(&text).map_err(|error| {
            format!(
                "the pinned schema `{}` is not JSON: {error}",
                file.display()
            )
        })
    }

    /// Writes the schema of `id` again from the producer's binary `binary`.
    fn refresh(&self, id: &str, binary: &str) -> Result<(), String> {
        let pin = self.pin.as_ref().map_err(Clone::clone)?;
        let version = output(binary, &["--version"])?;
        if !String::from_utf8_lossy(&version).contains(&pin.version) {
            return Err(format!(
                "the producer `{binary}` prints the version {}, and PIN names {}; move PIN before you copy its schemas",
                String::from_utf8_lossy(&version).trim(),
                pin.version
            ));
        }
        let shown = output(binary, &["schemas", "show", id, "--json"])?;
        let shown: Value = serde_json::from_slice(&shown)
            .map_err(|error| format!("`{binary} schemas show {id} --json` is not JSON: {error}"))?;
        let schema = shown
            .pointer("/data/0/schema")
            .ok_or_else(|| format!("`{binary} schemas show {id} --json` has no data[0].schema"))?;
        // Serializing a `Value` cannot fail.
        let text = serde_json::to_string_pretty(schema).unwrap_or_default() + "\n";
        write_golden(&self.file(id), text.as_bytes())
    }
}

/// Returns what `binary` prints on standard output with `args`, or the
/// problem when it cannot run or exits other than 0.
fn output(binary: &str, args: &[&str]) -> Result<Vec<u8>, String> {
    #[expect(
        clippy::disallowed_methods,
        reason = "the contracts check owns the runs of the producer that refresh its pinned schemas; a person runs the refresh and sees it, and the run still has no deadline of its own (KIT-PROC-1)"
    )]
    let ran = Command::new(binary)
        .args(args)
        .output()
        .map_err(|error| format!("the producer `{binary}` cannot start: {error}"))?;
    if !ran.status.success() {
        return Err(format!(
            "`{binary} {}` exited with {}",
            args.join(" "),
            ran.status
        ));
    }
    Ok(ran.stdout)
}

/// A property that the zero, null, required-key and new-kind probes of
/// [`check_reader_fixture`] leave alone, together with every key below it,
/// with the reason.
///
/// `pointer` is a JSON pointer into the fixture in which `*` stands for any
/// array index, such as `/data/*/mounts`.
#[derive(Clone, Copy, Debug)]
pub struct Exempt {
    /// The property's pointer, with `*` for any array index.
    pub pointer: &'static str,
    /// Why the probes leave it alone, such as "the producer writes the
    /// array only when it is not empty".
    pub reason: &'static str,
}

/// Checks that `D` reads the fixture `fixture` as the producer pinned in
/// `pinned` writes it, and probes the reader with changed copies of the
/// fixture, so a reader that turns an absent field into zero or empty
/// fails.
///
/// The check fails at the first of these steps that fails, and lists every
/// problem of that step:
///
/// 1. `PIN` and the schema of `D::SCHEMA` are present, or the schema of the
///    tool's failure document for a fixture of that document.
/// 2. The fixture validates against the schema.
/// 3. The fixture reads as `Answer<D>`, with no unknown envelope keys.
/// 4. A copy with every property the schema does not require removed
///    validates and reads. Nodes under `oneOf` and `anyOf` are left whole;
///    the later probes walk the branch each value fits.
/// 5. What the reader read from the fixture and from the minimal copy
///    writes back with no key the input lacked and no value where the input
///    held `null`, and validates against the schema.
/// 6. For each optional property, the reading with the key deleted differs
///    from the reading with the key set to its type's zero: `0`, `""`,
///    `[]`, `{}` or `false`. A key that only its branch requires counts as
///    optional when the document without it still validates. When the
///    key's own schema refuses the zero, the reading with the key deleted
///    instead must write no key that the copy lacks and no value where it
///    holds `null`.
/// 7. For each property, a document with the key set to `null` that the
///    schema refuses does not read. Where the property's own schema allows
///    `null`, the reading with `null` differs from the reading with the key
///    deleted and from the reading with the key set to its type's zero.
/// 8. For each required property, the reading with the key deleted is an
///    error, unless the document without it still validates because the
///    value then fits another `oneOf` or `anyOf` branch.
/// 9. The fixture with `zz_probe: 1` added to every object whose schema
///    allows more keys reads, and so does the fixture with each `kind` set
///    to `zz_probe`.
///
/// Steps 6, 7 and 8 and the new-kind probe of step 9 leave alone each
/// property `exempt` names and the keys below it, such as a summary the
/// reader ignores, and the keys whose absence crumbkit defines as empty: an
/// envelope's `next`, and
/// the `causes`, `fields`, `labels`, `related` and `alternatives` of a
/// failure document, of each entry of `failures`, and of each related
/// failure.
///
/// List each canned answer of a shell-script fake of the producer as a
/// fixture too, so the check validates what the fake prints.
///
/// # Panics
///
/// Panics when a step fails, naming the step, the fixture and each
/// property's pointer.
pub fn check_reader_fixture<D>(pinned: &Pinned, fixture: impl AsRef<Path>, exempt: &[Exempt])
where
    D: Data + Serialize,
    D::Extras: Serialize,
{
    let fixture = fixture.as_ref();
    let problems = check::<D>(pinned, fixture, exempt, refresh_binary());
    assert!(
        problems.is_empty(),
        "the reader of {} fails its contract with the fixture `{}`:\n{}",
        D::SCHEMA,
        fixture.display(),
        problems.join("\n")
    );
}

/// Returns the producer binary that `SNAPSHOTS=overwrite` copies schemas
/// from, when both are set.
fn refresh_binary() -> Option<String> {
    let assert = Assert::new().action_env(DEFAULT_ACTION_ENV);
    if assert.selected_action() != Action::Overwrite {
        return None;
    }
    #[expect(
        clippy::disallowed_methods,
        reason = "the contracts check owns the variable that names the producer it copies schemas from"
    )]
    let binary = std::env::var(PRODUCER_VARIABLE).ok();
    binary
}

/// Runs the steps of [`check_reader_fixture`] and returns the problems of
/// the first step that fails.
fn check<D>(
    pinned: &Pinned,
    fixture: &Path,
    exempt: &[Exempt],
    refresh: Option<String>,
) -> Vec<String>
where
    D: Data + Serialize,
    D::Extras: Serialize,
{
    let document = match fs::read_to_string(fixture)
        .map_err(|error| error.to_string())
        .and_then(|text| serde_json::from_str::<Value>(&text).map_err(|error| error.to_string()))
    {
        Ok(document) => document,
        Err(problem) => {
            return vec![format!(
                "step 2, fixture valid: the fixture does not read: {problem}"
            )];
        }
    };
    // A fixture of the tool's failure document validates against the
    // failure schema, and every other fixture against `D`'s.
    let failure_id = D::SCHEMA.tool().failure_id();
    let id = match document.get("schema") {
        Some(Value::String(id)) if *id == failure_id => failure_id,
        _ => D::SCHEMA.to_string(),
    };
    if let Some(binary) = refresh
        && let Err(problem) = pinned.refresh(&id, &binary)
    {
        return vec![format!("step 1, pinned schema: {problem}")];
    }
    let schema = match pinned.schema(&id) {
        Ok(schema) => schema,
        Err(problem) => return vec![format!("step 1, pinned schema: {problem}")],
    };
    probes::run::<D>(&schema, &document, exempt)
}

/// Checks that `T` reads each vector in `dir` as the vector says, such as
/// the failure vectors that crumbkit-client ships in `vectors/failure`.
///
/// A vector is a JSON file with a `document`, `reads` and, when `reads` is
/// true, the `reading` that `T` writes back. A document that `reads` false
/// must not read.
///
/// # Panics
///
/// Panics when `dir` holds no vector, or a vector does not read as it says,
/// naming each such vector.
pub fn check_vectors<T: DeserializeOwned + Serialize>(dir: impl AsRef<Path>) {
    let dir = dir.as_ref();
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .map(|entry| entry.path())
                .filter(|path| path.extension().is_some_and(|found| found == "json"))
                .collect()
        })
        .unwrap_or_default();
    files.sort();
    let mut problems = Vec::new();
    if files.is_empty() {
        problems.push(format!("the directory `{}` holds no vector", dir.display()));
    }
    for file in files {
        if let Err(problem) = check_vector::<T>(&file) {
            problems.push(format!("`{}`: {problem}", file.display()));
        }
    }
    assert!(
        problems.is_empty(),
        "the reader does not read its vectors as they say:\n{}",
        problems.join("\n")
    );
}

/// Returns the problem of one vector, if it has one.
fn check_vector<T: DeserializeOwned + Serialize>(file: &Path) -> Result<(), String> {
    let text = fs::read_to_string(file).map_err(|error| error.to_string())?;
    let vector: Value = serde_json::from_str(&text).map_err(|error| error.to_string())?;
    let document = vector.get("document").ok_or("the vector has no document")?;
    let read = serde_json::from_str::<T>(&document.to_string());
    match (vector.get("reads"), read) {
        (Some(Value::Bool(true)), Ok(read)) => {
            let written = serde_json::to_value(&read).map_err(|error| error.to_string())?;
            match vector.get("reading") {
                Some(reading) if *reading == written => Ok(()),
                Some(reading) => Err(format!(
                    "it reads as {written}, and the vector says {reading}"
                )),
                None => Err("the vector reads and has no reading".to_owned()),
            }
        }
        (Some(Value::Bool(true)), Err(error)) => Err(format!("it does not read: {error}")),
        (Some(Value::Bool(false)), Ok(_)) => {
            Err("it reads, and the vector says it is refused".to_owned())
        }
        (Some(Value::Bool(false)), Err(_)) => Ok(()),
        _ => Err("the vector's `reads` is not true or false".to_owned()),
    }
}
