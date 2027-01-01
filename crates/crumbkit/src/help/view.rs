//! The view flags `--fields`, `--long` and `--full`, and the rule that
//! decides from a command's document which of them the command offers.

use crate::document::ListingText;
use crate::refusal::Refusal;
use crate::{Document, Row, Shape, ViewFlags};

#[cfg(test)]
mod tests;

/// One of the output flags that shape a table: `--fields`, `--long` and
/// `--full`.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewFlag {
    /// `--fields`, which selects the columns of a table.
    Fields,
    /// `--long`, which adds the row type's long columns.
    Long,
    /// `--full`, which prints every field of every row in JSON.
    Full,
}

impl ViewFlag {
    /// Every view flag, in the order in which crumbkit checks them.
    #[doc(hidden)]
    pub const ALL: [Self; 3] = [Self::Fields, Self::Long, Self::Full];

    /// Returns the flag as a caller types it, such as `--long`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Fields => "--fields",
            Self::Long => "--long",
            Self::Full => "--full",
        }
    }

    /// Returns the clap id of the flag's argument in [`ViewFlags`].
    #[doc(hidden)]
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Fields => ViewFlags::FIELDS_ID,
            Self::Long => ViewFlags::LONG_ID,
            Self::Full => ViewFlags::FULL_ID,
        }
    }

    /// Returns the view flag whose clap id in [`ViewFlags`] is `id`.
    pub(crate) fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|flag| flag.id() == id)
    }
}

/// Why a command does not offer a view flag.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Unoffered {
    /// The command prints prose, which has no columns.
    Prose,
    /// The command's row type has no long columns, so `--long` adds none.
    NoLongColumns,
    /// The command's document has no envelope or its row type sets
    /// `Row::WHOLE`, so `--json` already prints every field.
    Unwrapped,
    /// The command's row type sets `Row::WHOLE` and names no columns.
    NoColumns,
    /// The command prints no result on standard output.
    NoResult,
}

/// What kind of output a command prints.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// One document whose result has the shape.
    Document(Shape),
}

/// What a command prints, as far as the view flags depend on it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Printed {
    pub(crate) kind: Kind,
    pub(crate) columns: &'static [&'static str],
    pub(crate) long: &'static [&'static str],
    pub(crate) text: &'static [&'static str],
    pub(crate) envelope: bool,
    pub(crate) whole: bool,
    pub(crate) listing: ListingText,
}

impl Printed {
    /// Returns what a command prints when its rows are `R`, printed as
    /// `document` with `kind`.
    pub(crate) fn of<R: Row, T>(kind: Kind, document: &Document<T>) -> Self {
        Self {
            kind,
            columns: R::COLUMNS,
            long: R::LONG_COLUMNS,
            text: R::TEXT_COLUMNS,
            envelope: document.get_envelope().wraps(),
            whole: R::WHOLE,
            listing: document.listing_text(),
        }
    }
}

/// Returns why a command that prints `printed` does not offer `flag`, or
/// `None` when it offers it.
pub(crate) const fn unoffered(printed: &Printed, flag: ViewFlag) -> Option<Unoffered> {
    if matches!(printed.kind, Kind::Document(Shape::Prose)) {
        return Some(Unoffered::Prose);
    }
    let no_columns = printed.whole && printed.columns.is_empty() && printed.long.is_empty();
    match flag {
        ViewFlag::Fields | ViewFlag::Long if no_columns => Some(Unoffered::NoColumns),
        ViewFlag::Long
            if printed.long.is_empty()
                && printed.text.is_empty()
                && !printed.listing.changed_by_long() =>
        {
            Some(Unoffered::NoLongColumns)
        }
        ViewFlag::Full if !printed.envelope || printed.whole => Some(Unoffered::Unwrapped),
        _ => None,
    }
}

/// Returns the refusal of `flag` on a command that does not offer it for
/// `reason`.
pub(crate) fn refusal(flag: ViewFlag, reason: Unoffered) -> Refusal {
    let does = match flag {
        ViewFlag::Fields => "--fields selects the columns of a table",
        ViewFlag::Long => "--long adds the long columns of a table",
        ViewFlag::Full => "--full prints every field of every row",
    };
    let hint = match (reason, flag) {
        (Unoffered::NoResult, ViewFlag::Fields) => "drop --fields",
        (Unoffered::NoResult, ViewFlag::Long) => "drop --long",
        (Unoffered::NoResult, ViewFlag::Full) => "drop --full",
        (Unoffered::Prose, ViewFlag::Full) | (Unoffered::Unwrapped, _) => {
            "drop --full, because --json already prints the whole result"
        }
        (Unoffered::Prose, _) => "use --json to read every field of the result",
        (Unoffered::NoLongColumns, _) => "use --fields to name the columns to show",
        (Unoffered::NoColumns, _) => "use --json to read every field of each row",
    };
    Refusal::flag_value(
        format!("{does}, and {}", because(reason)),
        hint.to_owned(),
        flag.name(),
        None,
    )
}

const fn because(reason: Unoffered) -> &'static str {
    match reason {
        Unoffered::Prose => "this command prints prose",
        Unoffered::NoLongColumns => "this command's rows have none",
        Unoffered::Unwrapped => "this command's JSON already holds every field",
        Unoffered::NoColumns => "this command's rows have no columns",
        Unoffered::NoResult => "this command prints no result",
    }
}

/// Reports whether `flag`, passed with `--json` when `json` is true, adds
/// nothing to the JSON of a command that prints `printed`.
pub(crate) const fn adds_nothing(printed: &Printed, flag: ViewFlag, json: bool) -> bool {
    let whole_result =
        matches!(printed.kind, Kind::Document(Shape::Prose)) || !printed.envelope || printed.whole;
    json && whole_result && matches!(flag, ViewFlag::Long | ViewFlag::Full)
}

/// Returns the note that says `flag` adds nothing to the JSON.
pub(crate) fn adds_nothing_note(flag: ViewFlag) -> String {
    format!(
        "note: {} adds nothing to --json here; the JSON already holds the whole result.",
        flag.name()
    )
}

/// Returns the first refusal of the view flags that the caller typed, or
/// `None` when the command accepts them.
pub(crate) fn typed_refusal(
    printed: Option<&Printed>,
    unoffered: impl Fn(ViewFlag) -> Option<Unoffered>,
    typed: impl Fn(ViewFlag) -> bool,
    json: bool,
) -> Option<Refusal> {
    ViewFlag::ALL.into_iter().find_map(|flag| {
        let accepted = !typed(flag) || printed.is_some_and(|p| adds_nothing(p, flag, json));
        if accepted {
            return None;
        }
        unoffered(flag).map(|reason| refusal(flag, reason))
    })
}
