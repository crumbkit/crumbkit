//! The text form of a failure, whose lines a person reads on standard error,
//! and the styles that its pieces carry at a terminal (ADR-0316).

#[cfg(feature = "miette")]
use super::label;
use super::{PreparedFailure, UNAVAILABLE, step};
use crate::Style;
use crate::printable::Printable;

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
///
/// When `err` carries styles, the `error:` label is bold red, as clap shows
/// it in a refusal, each command between backticks on a `help:` line is bold
/// and the `code:` line is dim. The other lines carry no style (ADR-0316).
pub(crate) fn write_crumbkit_text(err: &mut Printable, document: &PreparedFailure<'_>) {
    err.styled(Style::Error, format_args!("error:"));
    err.line(format_args!(" {}", document.message));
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
            write_help(err, &help);
            helped = true;
        }
    }
    if !helped {
        write_help(err, &step::no_step(UNAVAILABLE));
    }
    err.text(format_args!("  "));
    err.styled(Style::Dim, format_args!("{:<6} {}", "code:", document.code));
    err.line(format_args!(""));
    if let Some(url) = &document.url {
        write_labelled(err, "url:", url);
    }
}

/// Writes one indented line with `label` padded to the width of `cause:`,
/// so the values line up.
pub(super) fn write_labelled(err: &mut Printable, label: &str, value: &str) {
    err.line(format_args!("  {label:<6} {value}"));
}

/// Writes the `help:` line of `help`, with the text between each pair of
/// backticks in bold when `err` carries styles, because crumbkit writes a
/// command line between backticks. A `help` with an odd number of
/// backticks pairs none of them, so it prints without a style.
fn write_help(err: &mut Printable, help: &str) {
    err.text(format_args!("  {:<6} ", "help:"));
    if help.matches('`').count() % 2 == 1 {
        return err.line(format_args!("{help}"));
    }
    for (index, piece) in help.split('`').enumerate() {
        if index > 0 {
            err.text(format_args!("`"));
        }
        if index % 2 == 1 {
            err.styled(Style::Emphasis, format_args!("{piece}"));
        } else {
            err.text(format_args!("{piece}"));
        }
    }
    err.line(format_args!(""));
}
