//! Lengths of time and sizes as a person writes them on a command line or
//! in a configuration file.

use std::fmt;
use std::str::FromStr;
use std::time::Duration;

use jiff::SpanRelativeTo;
use jiff::fmt::friendly::SpanParser;
use schemars::{JsonSchema as _, Schema, SchemaGenerator};
use serde::Serializer;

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

/// The message of a refused size.
const NOT_A_SIZE: &str = "must be a size: a number and a unit, such as 512B, 1.5GiB, 50G or 500MB, where KiB, MiB, GiB and TiB, or K, M, G and T, count in 1024s, and KB, MB, GB and TB in 1000s";

/// The units of a size, each with the bytes it holds.
const SIZE_UNITS: &[(&str, u64)] = &[
    ("B", 1),
    ("KiB", 1 << 10),
    ("MiB", 1 << 20),
    ("GiB", 1 << 30),
    ("TiB", 1 << 40),
    ("K", 1 << 10),
    ("M", 1 << 20),
    ("G", 1 << 30),
    ("T", 1 << 40),
    ("KB", 1_000),
    ("MB", 1_000_000),
    ("GB", 1_000_000_000),
    ("TB", 1_000_000_000_000),
];

/// The binary units that a size prints in, from the kibibyte up.
const PRINTED_UNITS: &[&str] = &["KiB", "MiB", "GiB", "TiB", "PiB", "EiB"];

/// The most digits after a size's decimal point, which keeps the
/// arithmetic within a `u128`.
const MOST_DECIMALS: usize = 9;

/// A number of bytes, which prints as `1.5 GiB` and is its number of bytes
/// in JSON.
///
/// It parses with [`FromStr`] from a number and a unit: `B`, the binary
/// units `KiB`, `MiB`, `GiB` and `TiB` or their short forms `K`, `M`, `G`
/// and `T`, which count in powers of 1024, or the decimal units `KB`,
/// `MB`, `GB` and `TB`, which count in powers of 1000, such as `50GiB`. A
/// space may stand between the number and the unit, and space around the
/// text is ignored. The number may have up to 9 decimals, and the bytes
/// round down, so `1.5K` is 1536 and `1.0001K` is 1024. Units are case
/// sensitive.
///
/// It prints the bytes with `B` below 1024, and above that in the largest
/// binary unit up to `EiB` with one decimal, rounded to the nearest tenth,
/// such as `5.3 GiB`. Its [`Shown`](crate::Shown) JSON form is the number
/// of bytes, and it implements serde's `Serialize` and `JsonSchema`
/// through it, so a row can hold one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Size(pub u64);

impl FromStr for Size {
    type Err = String;

    /// Reads a size as the type's docs describe.
    ///
    /// # Errors
    ///
    /// Returns one message, which names the units with examples, for text
    /// that is not a size or names more bytes than a `u64` holds. The
    /// message never repeats the text.
    fn from_str(text: &str) -> Result<Self, String> {
        bytes(text.trim())
            .map(Self)
            .ok_or_else(|| NOT_A_SIZE.to_owned())
    }
}

/// Returns the bytes that `text` names, or `None`.
fn bytes(text: &str) -> Option<u64> {
    let number_end = text.find(|c: char| !(c.is_ascii_digit() || c == '.'))?;
    let (number, unit) = text.split_at(number_end);
    let (_, scale) = SIZE_UNITS
        .iter()
        .find(|(name, _)| *name == unit.trim_start())?;
    let (whole, fraction) = number.split_once('.').unwrap_or((number, ""));
    let empty_fraction = number.contains('.') && fraction.is_empty();
    if whole.is_empty() || empty_fraction || fraction.len() > MOST_DECIMALS {
        return None;
    }
    let digits = u128::from(whole.parse::<u64>().ok()?);
    let fraction_value = if fraction.is_empty() {
        0
    } else {
        u128::from(fraction.parse::<u64>().ok()?)
    };
    let denominator = 10_u128.pow(u32::try_from(fraction.len()).ok()?);
    let numerator = digits
        .checked_mul(denominator)?
        .checked_add(fraction_value)?
        .checked_mul(u128::from(*scale))?;
    u64::try_from(numerator / denominator).ok()
}

impl fmt::Display for Size {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.0 < 1024 {
            return write!(f, "{} B", self.0);
        }
        let bytes = u128::from(self.0);
        let mut unit: u128 = 1;
        for name in PRINTED_UNITS {
            unit *= 1024;
            let tenths = (bytes * 10 + unit / 2) / unit;
            if tenths < 10 * 1024 || Some(name) == PRINTED_UNITS.last() {
                return write!(f, "{}.{} {name}", tenths / 10, tenths % 10);
            }
        }
        write!(f, "{} B", self.0)
    }
}

impl crate::Shown for Size {
    fn json<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_u64(self.0)
    }

    fn schema(generator: &mut SchemaGenerator) -> Schema {
        u64::json_schema(generator)
    }
}

crate::shown!(Size);
