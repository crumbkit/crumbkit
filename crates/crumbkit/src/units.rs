//! Lengths of time as a person writes them on a command line or in a
//! configuration file.

use std::time::Duration;

use jiff::SpanRelativeTo;
use jiff::fmt::friendly::SpanParser;

#[cfg(test)]
mod tests;

/// The message of a refused length of time.
const NOT_A_DURATION: &str = "must be a length of time: a number and a unit, such as 500ms, 30s, 5m, 1h 30m, 7d or 2w, with days and weeks of 24 hours each, and no months or years";

/// Reads a length of time, such as `500ms`, `30s`, `5m`, `1h 30m`,
/// `2 hours`, `7d` or `2w`, with days and weeks of 24 hours each. Space
/// around the text is ignored, a space may stand between a number and its
/// unit, and a bare `0` is no time.
///
/// The grammar is jiff's friendly duration format, which also takes long
/// unit names such as `minutes` and a fraction on the smallest unit, such
/// as `1.5h`.
///
/// # Errors
///
/// Returns one message, which names the units with examples, for text that
/// is not a length of time: no unit, an unknown unit, a negative length,
/// months or years, or a length past jiff's range, which allows about
/// 19,998 years in each unit, such as at most 631,107,417,600 seconds. The
/// message never repeats the text, so a caller shows the text in its own
/// way, such as clap's quoting.
pub fn parse_duration(text: &str) -> Result<Duration, String> {
    let text = text.trim();
    if text == "0" {
        return Ok(Duration::ZERO);
    }
    let span = SpanParser::new()
        .parse_span(text)
        .map_err(|_| NOT_A_DURATION.to_owned())?;
    let signed = span
        .to_duration(SpanRelativeTo::days_are_24_hours())
        .map_err(|_| NOT_A_DURATION.to_owned())?;
    Duration::try_from(signed).map_err(|_| NOT_A_DURATION.to_owned())
}
