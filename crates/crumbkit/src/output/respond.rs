//! The steps of [`finish_to`](super::finish_to) after a tool's handler
//! returns: the refusal of bad flags, the handler's failure or the result,
//! the result's failures, and the dry-run line. Each piece is delivered
//! with its role, and the sink maps the role to a stream.

use std::io;

use super::dry_run::DRY_RUN_LINE;
use super::failure::{self, PreparedFailure};
use super::result::write_result;
use super::{Run, fields};
use crate::printable::Printable;
use crate::sink::role::{Deliver, Message};
use crate::{AsFailure, Document, Rows, Spelling, exit};

/// Prints the result to `sink` and returns the exit code as a number, as
/// [`finish_to`] describes.
#[expect(
    clippy::needless_pass_by_value,
    reason = "finish_to takes the result by value, as finish does, so a tool passes the result it built in the same way to either"
)]
pub(super) fn respond<T: Rows, E: AsFailure>(
    sink: &mut dyn Deliver,
    output: &mut Run,
    spelling: Spelling,
    document: Document<T>,
    result: Result<T, E>,
) -> u8 {
    let printing = output.printing();
    // A tool may finish an early failure in another document than its leaf
    // declares, so a failure is not checked against the document.
    if result.is_ok()
        && let Some(refusal) = fields::flags_refusal(output, document)
    {
        return refusal.print(
            sink,
            output.is_json(),
            spelling,
            printing,
            &mut output.command,
        );
    }
    let value = match &result {
        Ok(value) => value,
        Err(error) => {
            let json = output.is_json();
            let command = &mut output.command;
            failure::print(sink, json, spelling, printing, error.as_failure(), command);
            return printing.exit(error.as_failure().code());
        }
    };
    // A batch's failures are read once, so its JSON document and its text
    // form print the same fields. Every other result has `None` here.
    let failures: Option<Vec<PreparedFailure<'_>>> = value.failures().map(|failures| {
        let mut indexes = value.failure_indexes().iter();
        failures
            .into_iter()
            .map(|failure| {
                let key = indexes
                    .next()
                    .and_then(|&index| Some((index, value.key(index)?)));
                PreparedFailure::new(failure, spelling, &mut output.command, sink).keyed(key)
            })
            .collect()
    });
    let marks = value.marks();
    let code = match write_result(sink, output, document, value, failures.as_deref(), marks) {
        Ok(()) => 0,
        // A reader that stops early, as `shelf books list | head -1` does,
        // closes the pipe after it has read every line it wanted.
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => 0,
        Err(error) => {
            sink.report_failed_write(&error);
            1
        }
    };
    let dry_run_line =
        output.dry_mode && (!output.is_json() || !document.get_envelope().wraps()) && code == 0;
    let code = print_failures(sink, output, document, failures.as_deref(), code);
    let code = if code == 0 && marks.problems > 0 {
        exit::problem_rows()
    } else {
        code
    };
    if dry_run_line {
        let line = Printable::of_line(format_args!("{DRY_RUN_LINE}"));
        let _ = sink.message(Message::DryRun, &line);
    }
    code
}

/// Prints the failures of a batch or a prose result in text, unless the JSON
/// document holds them in its envelope, and returns the exit code.
fn print_failures<T: Rows>(
    sink: &mut dyn Deliver,
    output: &Run,
    document: Document<T>,
    failures: Option<&[PreparedFailure<'_>]>,
    code: u8,
) -> u8 {
    let Some(failures) = failures else {
        return code;
    };
    #[cfg(feature = "tracing")]
    if let Some(first) = failures.first() {
        crate::trace::spans::failed(first.code());
    }
    // A document without the envelope has no `failures` field, so its
    // failures print as text even with `--json`.
    if !output.is_json() || !document.get_envelope().wraps() {
        for failure in failures {
            failure::deliver_text(sink, failure);
        }
    }
    match failures.first() {
        Some(first) => output.printing().exit(first.failure().code()),
        None => code,
    }
}
