//! Tests for the rule that decides which view flags a command offers.

use super::{
    Kind, Printed, Unoffered, ViewFlag, adds_nothing, adds_nothing_note, typed_refusal, unoffered,
};
use crate::document::ListingText;

/// A listing's text that does nothing beyond its columns.
const PLAIN: ListingText = ListingText {
    only_problems: false,
    long_note: false,
};

#[test]
fn a_stream_without_the_envelope_offers_fields_and_refuses_full() {
    let printed = Printed {
        kind: Kind::Stream,
        columns: &["id"],
        long: &[],
        text: &[],
        envelope: false,
        headed: false,
        whole: false,
        listing: PLAIN,
    };

    assert_eq!(unoffered(&printed, ViewFlag::Fields), None);
    assert_eq!(
        unoffered(&printed, ViewFlag::Full),
        Some(Unoffered::Unwrapped)
    );
}

#[test]
fn a_document_that_lists_only_problems_offers_long_without_long_columns() {
    let printed = Printed {
        kind: Kind::Document(crate::Shape::Listing),
        columns: &["id"],
        long: &[],
        text: &[],
        envelope: true,
        headed: false,
        whole: false,
        listing: ListingText {
            only_problems: true,
            ..PLAIN
        },
    };

    assert_eq!(unoffered(&printed, ViewFlag::Long), None);
    let every_row = Printed {
        listing: PLAIN,
        ..printed
    };
    assert_eq!(
        unoffered(&every_row, ViewFlag::Long),
        Some(Unoffered::NoLongColumns)
    );
}

#[test]
fn a_document_that_declares_a_long_note_offers_long_without_long_columns() {
    let printed = Printed {
        kind: Kind::Document(crate::Shape::Listing),
        columns: &["id"],
        long: &[],
        text: &[],
        envelope: true,
        headed: false,
        whole: false,
        listing: ListingText {
            long_note: true,
            ..PLAIN
        },
    };

    assert_eq!(unoffered(&printed, ViewFlag::Long), None);
    let unnoted = Printed {
        listing: PLAIN,
        ..printed
    };
    assert_eq!(
        unoffered(&unnoted, ViewFlag::Long),
        Some(Unoffered::NoLongColumns)
    );
}

/// Returns what a listing of whole rows with one column and no long
/// columns prints.
const fn whole_listing() -> Printed {
    Printed {
        kind: Kind::Document(crate::Shape::Listing),
        columns: &["id"],
        long: &[],
        text: &[],
        envelope: true,
        headed: false,
        whole: true,
        listing: PLAIN,
    }
}

#[test]
fn long_and_full_add_nothing_to_the_json_of_whole_rows() {
    let printed = whole_listing();

    assert!(adds_nothing(&printed, ViewFlag::Long, true));
    assert!(adds_nothing(&printed, ViewFlag::Full, true));
    assert!(!adds_nothing(&printed, ViewFlag::Fields, true));
}

#[test]
fn long_and_full_without_json_are_not_accepted_as_adding_nothing() {
    let printed = whole_listing();

    assert!(!adds_nothing(&printed, ViewFlag::Long, false));
    assert!(!adds_nothing(&printed, ViewFlag::Full, false));
}

#[test]
fn long_and_full_with_json_on_rows_that_do_not_print_whole_are_not_accepted_as_adding_nothing() {
    let printed = Printed {
        whole: false,
        ..whole_listing()
    };

    assert!(!adds_nothing(&printed, ViewFlag::Long, true));
    assert!(!adds_nothing(&printed, ViewFlag::Full, true));
}

#[test]
fn the_note_names_the_flag_that_adds_nothing() {
    assert_eq!(
        adds_nothing_note(ViewFlag::Long),
        "note: --long adds nothing to --json here; the JSON already holds the whole result."
    );
    assert_eq!(
        adds_nothing_note(ViewFlag::Full),
        "note: --full adds nothing to --json here; the JSON already holds the whole result."
    );
}

/// A stream of rows without the envelope, which offers `--fields` and
/// refuses `--full`.
const UNWRAPPED_STREAM: Printed = Printed {
    kind: Kind::Stream,
    columns: &["id"],
    long: &[],
    text: &[],
    envelope: false,
    headed: false,
    whole: false,
    listing: PLAIN,
};

/// A headed document, whose text prints each answer's bytes.
const HEADED: Printed = Printed {
    kind: Kind::Document(crate::Shape::Listing),
    columns: &["id"],
    long: &[],
    text: &[],
    envelope: true,
    headed: true,
    whole: false,
    listing: PLAIN,
};

/// Returns the refusal message of `typed_refusal` for `printed` when the
/// caller typed `flags`, or `None` when it admits them.
fn typed_refusal_message(printed: &Printed, flags: &[ViewFlag], json: bool) -> Option<String> {
    typed_refusal(
        Some(printed),
        |flag| unoffered(printed, flag),
        |flag| flags.contains(&flag),
        json,
    )
    .map(|refusal| refusal.message().to_owned())
}

#[test]
fn a_typed_view_flag_that_the_command_does_not_offer_is_refused() {
    let message = typed_refusal_message(&UNWRAPPED_STREAM, &[ViewFlag::Full], false);

    assert_eq!(
        message.as_deref(),
        Some(
            "--full prints every field of every row, and this command's JSON already holds every field"
        )
    );
}

#[test]
fn a_typed_view_flag_that_adds_nothing_to_the_json_is_admitted() {
    let message = typed_refusal_message(&UNWRAPPED_STREAM, &[ViewFlag::Full], true);

    assert_eq!(message, None);
}

#[test]
fn fields_without_json_on_a_headed_document_is_refused() {
    let message = typed_refusal_message(&HEADED, &[ViewFlag::Fields], false);

    assert_eq!(
        message.as_deref(),
        Some(
            "--fields selects the fields of JSON rows, and this command's text prints each answer's bytes"
        )
    );
}

#[test]
fn fields_with_json_on_a_headed_document_is_admitted() {
    let message = typed_refusal_message(&HEADED, &[ViewFlag::Fields], true);

    assert_eq!(message, None);
}

#[test]
fn an_unoffered_flag_is_refused_before_fields_without_json_on_a_headed_document() {
    let message = typed_refusal_message(&HEADED, &[ViewFlag::Fields, ViewFlag::Long], false);

    assert_eq!(
        message.as_deref(),
        Some(
            "--long adds the long columns of a table, and this command's text prints each answer's bytes"
        )
    );
}

#[test]
fn a_typed_view_flag_on_a_command_that_prints_no_result_is_refused() {
    let refusal = typed_refusal(
        None,
        |_| Some(Unoffered::NoResult),
        |flag| flag == ViewFlag::Long,
        true,
    );

    assert_eq!(
        refusal.as_ref().map(crate::refusal::Refusal::message),
        Some("--long adds the long columns of a table, and this command prints no result")
    );
}

#[test]
fn a_typed_view_flag_on_a_command_without_a_document_is_admitted() {
    let refusal = typed_refusal(None, |_| None, |flag| flag == ViewFlag::Long, false);

    assert!(refusal.is_none());
}
