//! How `finish` and a refusal print a failure: as a message in text, or as
//! the `<tool>/failure/v1` JSON document that is the run's result, whose id
//! takes the tool's name (ADR-0079, ADR-0128). The sink writes a message to
//! standard error and the result to standard output.

use std::borrow::Cow;
use std::fmt;
use std::io::{self, Write};

use clap::Command;
use clap::builder::StyledStr;
use serde::Serialize;
use serde::ser::{SerializeMap, Serializer};

use super::layout;
use super::layout::JsonLayout;
use crate::help::exit;
use crate::printable::Printable;
use crate::sink::role::{Deliver, Message, Role};
use crate::tool::Exit;
use crate::{Code, Document, Failure, FieldValue, Spelling, Tool, ToolName};

#[cfg(feature = "miette")]
pub(crate) mod label;
mod prepared;
#[cfg(feature = "miette")]
mod related;
mod schema;
mod step;
#[cfg(test)]
mod tests;

pub(crate) use self::schema::{document_schema, entry_schema};
pub use self::step::RecoveryStep;

/// The id of the JSON document that a failure prints with `--json`, which
/// a tool's output prints with the tool's name in place of `crumbkit`.
const FAILURE: Document<()> = Document::new(
    "crumbkit",
    "failure",
    1,
    "The document that a command prints on standard output when it fails with --json.",
);

/// The failure document's id and description, without its result type,
/// as `schemas list` serves it.
pub(crate) const DOCUMENT: Document<()> = FAILURE;

/// The reason a failure prints when its `Recovery::Run` or
/// `Recovery::Terminal` call cannot be
/// rendered, because the call does not resolve.
const UNAVAILABLE: &str = "the suggested command is not available";

/// What the tool record decides about each failure that crumbkit prints: the
/// layout of a JSON document and the exit codes. Its default is one line and
/// no exits.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Printing {
    /// The layout of a JSON document.
    pub(crate) layout: JsonLayout,
    /// The exit codes that the tool record declares (ADR-0037).
    pub(crate) exits: &'static [Exit],
}

impl Printing {
    /// Returns what `tool` decides about failures.
    pub(crate) fn of(tool: &Tool) -> Self {
        Self {
            layout: tool.get_output().get_json_layout(),
            exits: tool.get_failures().get_exits(),
        }
    }

    /// Returns the exit code of a run whose first failure has `code`, as
    /// [`Tool::failure_exit`] describes.
    pub(crate) fn exit(self, code: Code<'_>) -> u8 {
        exit::failure_exit(self.exits, code)
    }

    /// Returns the exit code of the exit that lists `code`, or `None`, as
    /// [`Run::listed_exit`](crate::Run::listed_exit) describes.
    pub(crate) fn listed_exit(self, code: Code<'_>) -> Option<u8> {
        exit::listed_exit(self.exits, code)
    }
}

/// Prints `failure` to `sink`: as a failure message in text, or with `json`
/// as one document that is the run's result, in the layout that `printing`
/// names. A `Recovery::Run` call renders against `command`, which builds the
/// branch that the call names.
///
/// The caller returns the exit code, which `printing` gives for the
/// failure's code (ADR-0002). The flags `--long`, `--full` and `--fields`
/// do not change a failure.
pub(crate) fn print(
    sink: &mut dyn Deliver,
    json: bool,
    spelling: Spelling,
    printing: Printing,
    failure: &dyn Failure,
    command: &mut Command,
) {
    let document = PreparedFailure::new(failure, spelling, command, sink);
    print_prepared(
        sink,
        json,
        printing.layout,
        &document,
        Message::Failure,
        None,
        None,
    );
}

/// Prints `document` to `sink`: in text as the message `text`, or with
/// `json` as one document in `layout` that is the run's result
/// (ADR-0128). When `page` is set, the text form is `page` in place of
/// crumbkit's lines, delivered as refusal help, as a refused command line
/// that stops at a group prints that group's help page. The failure
/// document does not change. When the sink styles the message `text`,
/// `restyle` turns the composed text into its styled form (ADR-0131).
///
/// Each form is composed whole before it is delivered, so the sink takes
/// it as one piece.
pub(crate) fn print_prepared(
    sink: &mut dyn Deliver,
    json: bool,
    layout: JsonLayout,
    document: &PreparedFailure<'_>,
    text: Message,
    page: Option<&StyledStr>,
    restyle: Option<&dyn Fn(&str) -> String>,
) {
    #[cfg(feature = "tracing")]
    crate::trace::spans::failed(document.code());
    if let (false, Some(page)) = (json, page) {
        let styled = sink.styles(Role::Message(Message::RefusalHelp));
        let page = Printable::page(page, styled);
        // A message is the last thing to report, so a failure to deliver
        // it goes unreported.
        let _ = sink.message(Message::RefusalHelp, &page);
        return;
    }
    if !json {
        let mut message = Printable::with_capacity(COMPOSED);
        write_crumbkit_text(&mut message, document);
        if let Some(restyle) = restyle.filter(|_| sink.styles(Role::Message(text))) {
            message = message.restyled(restyle);
        }
        // A message is the last thing to report, so a failure to deliver
        // it goes unreported.
        let _ = sink.message(text, &message);
        return;
    }
    let mut bytes = Vec::with_capacity(COMPOSED);
    let delivered = layout::write(&mut bytes, document, layout).and_then(|()| sink.result(&bytes));
    if let Err(error) = delivered {
        // A reader that closed the pipe early has stopped reading, so only
        // another failure to write the result is reported.
        if error.kind() != io::ErrorKind::BrokenPipe {
            sink.report_failed_write(&error);
        }
    }
}

/// Delivers the text form of `document` to `sink` as a failure message in
/// one piece, as a batch's failures print. A message is the last thing to
/// report, so a failure to deliver it goes unreported.
pub(crate) fn deliver_text(sink: &mut dyn Deliver, document: &PreparedFailure<'_>) {
    let mut message = Printable::with_capacity(COMPOSED);
    write_crumbkit_text(&mut message, document);
    let _ = sink.message(Message::Failure, &message);
}

/// The capacity that a failure's text or document is composed in, which
/// holds a failure of a few lines without growing.
const COMPOSED: usize = 512;

/// A failure ready to print: its printed code, its
/// message and causes, its recovery and alternatives rendered against the
/// tool's command tree, its fields and, with the `miette` feature, its
/// labels.
///
/// crumbkit prepares every failure that it prints once, and writes the
/// `<tool>/failure/v1` document and its text form from the same fields.
pub(crate) struct PreparedFailure<'a> {
    /// The failure that crumbkit prepared.
    failure: &'a dyn Failure,
    /// The tool whose name the failure document's id takes (ADR-0079).
    tool: ToolName,
    /// The failure's printed code.
    code: String,
    /// The failure's `Display`.
    message: String,
    /// The `Display` of each error in the failure's `source()` chain, in
    /// order.
    causes: Vec<String>,
    /// The reasons the failure lists side by side, from `Failure::causes`,
    /// in order.
    listed: Vec<String>,
    /// The labels of the failure's miette diagnostic, in the order it gives
    /// them. It is empty when the failure has no diagnostic.
    #[cfg(feature = "miette")]
    labels: Vec<label::Label>,
    /// The related diagnostics of the failure's miette diagnostic, in the
    /// order it gives them. It is empty when the failure has no diagnostic.
    #[cfg(feature = "miette")]
    related: Vec<related::Related>,
    /// The failure's recovery, with a `Recovery::Run` call rendered as text,
    /// or the first alternative that offers a step when the recovery offers
    /// none.
    step: RecoveryStep,
    /// The failure's other alternatives that offer a step, in order.
    alternatives: Vec<RecoveryStep>,
    /// The failure's fields whose names follow the rule and come first, in
    /// order.
    fields: Vec<(String, FieldValue<'static>)>,
    /// The page that explains the failure, when there is one.
    url: Option<String>,
    /// The failure's reviewed sentence, when it has one.
    sentence: Option<&'static str>,
    /// clap's usage lines of a refused command line, each without clap's
    /// `Usage:` label, which the text form prints under the `error:` line.
    /// It is empty for every other failure.
    usage: &'a [String],
    /// The position of the failure's key among a batch's keys, counted from
    /// 0, and the key, or `None` for a failure that has no key.
    key: Option<(usize, &'a str)>,
}

impl<'a> PreparedFailure<'a> {
    /// Reads `failure` into the fields that `finish` prints. It spells the
    /// failure's code with `spelling`, and renders a `Recovery::Run` call
    /// against `command`, which builds the branch that the call names.
    ///
    /// It leaves out each field of the failure whose name breaks the rule,
    /// and each field that repeats an earlier name, and a debug build, such
    /// as the one a tool's tests run, delivers a warning that names the field
    /// to `sink`, so a test that compares standard error shows it. A debug
    /// build also delivers a warning to `sink` for each `Recovery::Run` call
    /// of the recovery or an alternative that does not render, with the
    /// reason, so a test sees a recovery that names a command the tool lacks.
    /// A release build delivers neither. Each warning is delivered before the
    /// failure prints.
    pub(crate) fn new(
        failure: &'a dyn Failure,
        spelling: Spelling,
        command: &mut Command,
        sink: &mut dyn Deliver,
    ) -> Self {
        let code = failure.code();
        // Every code that crumbkit prints is spelled here, so crumbkit
        // reports the run's code to the observer here (ADR-0057).
        crate::events::failed(spelling, code);
        let causes = std::iter::successors(failure.source(), |error| error.source())
            .map(ToString::to_string)
            .collect();
        // A failure that lists no causes returns an empty `Vec`, which does
        // not allocate.
        let listed = failure.causes();
        let mut unrendered = Vec::new();
        let preferred = RecoveryStep::offered(failure.recovery(), &mut *command, &mut unrendered);
        // A failure without alternatives returns an empty `Vec`, and
        // collecting an empty iterator does not allocate.
        let mut alternatives: Vec<RecoveryStep> = failure
            .alternatives()
            .into_iter()
            .filter_map(|recovery| {
                RecoveryStep::offered(recovery, &mut *command, &mut unrendered).ok()
            })
            .collect();
        let step = match preferred {
            Ok(step) => step,
            Err(none) if alternatives.is_empty() => none,
            Err(_) => alternatives.remove(0),
        };
        #[cfg(feature = "miette")]
        let diagnostic = failure.diagnostic();
        let code = spelling.spell(code);
        if cfg!(debug_assertions) {
            for reason in &unrendered {
                warn(
                    sink,
                    format_args!(
                        "warning: {} left out a recovery of the failure {code}, because {reason}",
                        spelling.tool().name()
                    ),
                );
            }
        }
        let fields = read_fields(failure, &code, spelling.tool(), sink);
        Self {
            failure,
            tool: spelling.tool(),
            code,
            message: failure.to_string(),
            causes,
            listed,
            // A failure without a diagnostic costs one `None` check, and an
            // empty `Vec` does not allocate.
            #[cfg(feature = "miette")]
            labels: diagnostic.map_or_else(Vec::new, |diagnostic| {
                label::read(diagnostic, diagnostic.source_code())
            }),
            #[cfg(feature = "miette")]
            related: diagnostic.map_or_else(Vec::new, |diagnostic| {
                related::read(diagnostic, diagnostic.source_code())
            }),
            step,
            alternatives,
            fields,
            url: failure.url().map(str::to_owned),
            sentence: failure.sentence(),
            usage: &[],
            key: None,
        }
    }

    /// Returns the failure with clap's usage lines `usage`, which its text
    /// form prints under the `error:` line and its document leaves out.
    pub(crate) const fn with_usage(mut self, usage: &'a [String]) -> Self {
        self.usage = usage;
        self
    }

    /// Returns the failure with the position of its key among a batch's
    /// keys and the key, which its document and its text print.
    pub(super) const fn keyed(mut self, key: Option<(usize, &'a str)>) -> Self {
        self.key = key;
        self
    }

    /// Returns the position of the failure's key among a batch's keys, or
    /// `None` for a failure that has no key.
    pub(super) fn index(&self) -> Option<usize> {
        self.key.map(|(index, _)| index)
    }
}

/// Returns how many of `listed`, a batch's failures in the order of their
/// keys, come before the key at `position`. A failure without a key comes
/// after every key.
pub(super) fn before(listed: &[PreparedFailure<'_>], position: usize) -> usize {
    listed
        .iter()
        .take_while(|failure| failure.index().is_some_and(|index| index < position))
        .count()
}

/// Returns the fields of `failure` whose names follow the rule and come
/// first, each without the entries of its objects whose keys repeat an
/// earlier key of their object. In a debug build it delivers a warning to
/// `sink` for each field and each key that it leaves out, which names
/// `code` and `tool`.
///
/// A failure without fields returns an empty `Vec`, which does not allocate.
fn read_fields(
    failure: &dyn Failure,
    code: &str,
    tool: ToolName,
    sink: &mut dyn Deliver,
) -> Vec<(String, FieldValue<'static>)> {
    let mut fields: Vec<(String, FieldValue<'static>)> = Vec::new();
    for field in failure.fields() {
        let reason = if !field.follows_name_rule() {
            "a field name is one or more lowercase ASCII letters, digits and underscores"
        } else if fields.iter().any(|(name, _)| name == field.name()) {
            "an earlier field has that name"
        } else {
            let mut value = field.value().clone().into_owned();
            let mut repeated = Vec::new();
            drop_repeated_keys(&mut value, &mut repeated);
            if cfg!(debug_assertions) {
                for key in repeated {
                    warn(
                        sink,
                        format_args!(
                            "warning: {} left out the key {key:?} of an object in the field {:?} of the failure {code}, because an earlier key of that object has that name",
                            tool.name(),
                            field.name()
                        ),
                    );
                }
            }
            fields.push((field.name().to_owned(), value));
            continue;
        };
        if cfg!(debug_assertions) {
            warn(
                sink,
                format_args!(
                    "warning: {} left out the field {:?} of the failure {code}, because {reason}",
                    tool.name(),
                    field.name()
                ),
            );
        }
    }
    fields
}

/// Delivers `line` to `sink` as a warning that only a debug build prints.
/// A message is the last thing to report, so a failure to deliver it goes
/// unreported.
fn warn(sink: &mut dyn Deliver, line: fmt::Arguments<'_>) {
    let _ = sink.message(Message::DebugWarning, &Printable::of_line(line));
}

/// Removes from each object inside `value` every entry whose key an
/// earlier entry of the same object has, and adds each removed key to
/// `repeated`, so the JSON object holds each key once (RFC 8259). A value
/// without objects is left unchanged and allocates nothing.
fn drop_repeated_keys(value: &mut FieldValue<'static>, repeated: &mut Vec<String>) {
    match value {
        FieldValue::List(items) => {
            for item in items {
                drop_repeated_keys(item, repeated);
            }
        }
        FieldValue::Object(entries) => {
            let mut kept: Vec<(Cow<'static, str>, FieldValue<'static>)> =
                Vec::with_capacity(entries.len());
            for (key, mut value) in std::mem::take(entries) {
                if kept.iter().any(|(earlier, _)| *earlier == key) {
                    repeated.push(key.into_owned());
                } else {
                    drop_repeated_keys(&mut value, repeated);
                    kept.push((key, value));
                }
            }
            *entries = kept;
        }
        // A scalar or null holds no object. `FieldValue` is
        // `#[non_exhaustive]`, so a new variant that holds values gets its
        // own arm in the release that adds it.
        _ => {}
    }
}

/// Writes crumbkit's text form of `document` to `err`, as shelf's
/// golden file [`books-show-7.stderr`][books-show-7] shows.
///
/// A `usage:` line for each of clap's usage lines of a refused command line
/// follows the `error:` line, as shelf's golden file
/// [`books-show-no-ids.stderr`][books-show-no-ids] shows. A `key:` line
/// follows when the failure belongs to a
/// key of a batch, and gives the key and its index. A `cause:` line for
/// each error of the `source()` chain follows, then one for each cause that
/// `Failure::causes` lists, a `help:` line
/// for each alternative follows the recovery's `help:` line, and a `url:`
/// line follows the `code:` line when the failure has a url. With the
/// `miette` feature, an `at:` line for each label of the failure's
/// diagnostic follows the causes. When the span could be read, the lines
/// that it covers follow with one line before and after and a caret
/// underline, and labels on nearby lines share their lines, as
/// `label::write_text` describes. Each control character, each Unicode format
/// character, such as a bidirectional override or a zero-width space, and each
/// line or paragraph separator, U+2028 or U+2029, in a value prints as its
/// escape. Each line therefore stays one line
/// and shows its text in the order it was written.
///
/// [books-show-7]: https://github.com/crumbkit/crumbkit/blob/main/examples/shelf/tests/golden/books-show-7.stderr
/// [books-show-no-ids]: https://github.com/crumbkit/crumbkit/blob/main/examples/shelf/tests/golden/books-show-no-ids.stderr
///
/// A `help:` line holds only a command line that prints as the caller types
/// it. A recovery whose command line holds an escaped character or a
/// backtick gives its place to the first alternative that prints, or says
/// that the command is not available when there is none (ADR-0271).
pub(crate) fn write_crumbkit_text(err: &mut Printable, document: &PreparedFailure<'_>) {
    err.line(format_args!("error: {}", document.message));
    for usage in document.usage {
        write_labelled(err, "usage:", usage);
    }
    if let Some((index, key)) = document.key {
        write_labelled(err, "key:", &format!("{key} (index {index})"));
    }
    for cause in document.causes.iter().chain(&document.listed) {
        write_labelled(err, "cause:", cause);
    }
    #[cfg(feature = "miette")]
    label::write_text(err, &document.labels);
    let mut helped = false;
    for step in std::iter::once(&document.step).chain(&document.alternatives) {
        if let Some(help) = step.help(&document.fields) {
            write_labelled(err, "help:", &help);
            helped = true;
        }
    }
    if !helped {
        write_labelled(err, "help:", &step::no_step(UNAVAILABLE));
    }
    write_labelled(err, "code:", &document.code);
    if let Some(url) = &document.url {
        write_labelled(err, "url:", url);
    }
}

/// Writes one indented line with `label` padded to the width of `cause:`,
/// so the values line up.
fn write_labelled(err: &mut Printable, label: &str, value: &str) {
    err.line(format_args!("  {label:<6} {value}"));
}

/// Writes `document` to `out` as the `<tool>/failure/v1` JSON document in
/// `layout`, then flushes `out`. A stream passes `JsonLayout::OneLine`, so
/// each of its failures stays one line.
pub(super) fn write_json(
    out: &mut impl Write,
    layout: JsonLayout,
    document: &PreparedFailure<'_>,
) -> io::Result<()> {
    layout::write(out, document, layout)?;
    out.flush()
}

impl PreparedFailure<'_> {
    /// Writes every field of the document after `schema` into `map`: `key`
    /// and `index` when the failure belongs to a key of a batch, `code`,
    /// `message`, `cause` when the failure has a source, `causes` when the
    /// failure lists at least one cause, `fields` when the
    /// failure names at least one value, `labels` when the
    /// failure has a diagnostic with at least one label, `related` when that
    /// diagnostic has related diagnostics, `recovery`,
    /// `alternatives` when at least one alternative offers a step, `url`
    /// when the failure has one, and `sentence` when the failure has one. The failure document and an entry of
    /// a batch's `failures` both write their fields here, so the two differ
    /// only in `schema`.
    ///
    /// `cause` is one string, the causes joined with `: `, as a log line
    /// shows a chain of errors.
    fn serialize_fields<M: SerializeMap>(&self, map: &mut M) -> Result<(), M::Error> {
        if let Some((index, key)) = self.key {
            map.serialize_entry("key", key)?;
            map.serialize_entry("index", &index)?;
        }
        map.serialize_entry("code", &self.code)?;
        map.serialize_entry("message", &self.message)?;
        if !self.causes.is_empty() {
            map.serialize_entry("cause", &self.causes.join(": "))?;
        }
        if !self.listed.is_empty() {
            map.serialize_entry("causes", &self.listed)?;
        }
        if !self.fields.is_empty() {
            map.serialize_entry("fields", &Fields(&self.fields))?;
        }
        #[cfg(feature = "miette")]
        if !self.labels.is_empty() {
            map.serialize_entry("labels", &self.labels)?;
        }
        #[cfg(feature = "miette")]
        if !self.related.is_empty() {
            map.serialize_entry("related", &self.related)?;
        }
        map.serialize_entry("recovery", &self.step)?;
        if !self.alternatives.is_empty() {
            map.serialize_entry("alternatives", &self.alternatives)?;
        }
        if let Some(url) = &self.url {
            map.serialize_entry("url", url)?;
        }
        if let Some(sentence) = self.sentence {
            map.serialize_entry("sentence", sentence)?;
        }
        Ok(())
    }
}

/// Serializes the `<tool>/failure/v1` document: `schema`, then the fields
/// that `PreparedFailure::serialize_fields` writes.
impl Serialize for PreparedFailure<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("schema", &format_args!("{}", self.tool.document(FAILURE)))?;
        self.serialize_fields(&mut map)?;
        map.end()
    }
}

/// A failure's fields, which serialize as one JSON object in their order.
struct Fields<'a>(&'a [(String, FieldValue<'static>)]);

impl Serialize for Fields<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for (name, value) in self.0 {
            map.serialize_entry(name, value)?;
        }
        map.end()
    }
}

/// One entry of a batch's `failures` array: the fields of the
/// `<tool>/failure/v1` document without `schema`.
pub(super) struct Entry<'a>(pub(super) &'a PreparedFailure<'a>);

impl Serialize for Entry<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(None)?;
        self.0.serialize_fields(&mut map)?;
        map.end()
    }
}
