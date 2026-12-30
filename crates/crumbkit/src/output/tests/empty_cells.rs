//! Tests for the word that `Row::empty_cell` gives the empty cells of a
//! column (ADR-0318).

use schemars::JsonSchema;
use serde::Serialize;

use super::finish_with;
use crate::{Document, Row};

/// What one command changed, with the people it removed and the groups it
/// could not read.
#[derive(Clone, Debug, Serialize, JsonSchema)]
struct Revoked {
    /// The site.
    site: &'static str,
    /// The people who lost access, or null when the tool could not read them.
    removed: Option<Vec<&'static str>>,
    /// The site's labels.
    labels: Vec<&'static str>,
}

impl Row for Revoked {
    const COLUMNS: &'static [&'static str] = &["site", "removed", "labels"];

    fn empty_cell(column: &str) -> Option<&'static str> {
        (column == "removed").then_some("none")
    }
}

/// The same change in a row type without a word.
#[derive(Clone, Debug, Serialize, JsonSchema)]
struct Plain {
    /// The site.
    site: &'static str,
    /// The people who lost access, or null when the tool could not read them.
    removed: Option<Vec<&'static str>>,
    /// The site's labels.
    labels: Vec<&'static str>,
}

impl From<Revoked> for Plain {
    fn from(change: Revoked) -> Self {
        Self {
            site: change.site,
            removed: change.removed,
            labels: change.labels,
        }
    }
}

impl Row for Plain {
    const COLUMNS: &'static [&'static str] = Revoked::COLUMNS;
}

const REVOKED: Document<Vec<Revoked>> = Document::new("tool", "revoked", 1, "The test rows.");
const PLAIN: Document<Vec<Plain>> = Document::new("tool", "revoked", 1, "The test rows.");

/// Returns the change of `site` that removed `removed`.
fn revoked(site: &'static str, removed: Option<&[&'static str]>) -> Revoked {
    Revoked {
        site,
        removed: removed.map(<[_]>::to_vec),
        labels: Vec::new(),
    }
}

#[test]
fn a_column_with_a_word_prints_when_every_cell_is_empty() {
    let finished = finish_with(&[], REVOKED, vec![revoked("docs", Some(&[]))]);

    assert_eq!(finished.out, "SITE  REMOVED\ndocs  none\n");
}

#[test]
fn an_unread_value_shows_a_dash_beside_the_word_of_an_empty_one() {
    let rows = vec![
        revoked("docs", Some(&["ana", "ben"])),
        revoked("blog", Some(&[])),
        revoked("wiki", None),
    ];

    let finished = finish_with(&[], REVOKED, rows);

    assert_eq!(
        finished.out,
        "SITE  REMOVED\ndocs  ana, ben\nblog  none\nwiki  -\n"
    );
}

#[test]
fn a_column_with_a_word_prints_when_no_row_could_be_read() {
    let finished = finish_with(&[], REVOKED, vec![revoked("wiki", None)]);

    assert_eq!(finished.out, "SITE  REMOVED\nwiki  -\n");
}

#[test]
fn fields_prints_the_word_too() {
    let flags = ["--fields", "removed,labels"];
    let finished = finish_with(&flags, REVOKED, vec![revoked("docs", Some(&[]))]);

    assert_eq!(finished.out, "REMOVED  LABELS\nnone     -\n");
}

#[test]
fn every_json_view_is_the_same_with_and_without_the_word() {
    let rows = [revoked("docs", Some(&[])), revoked("wiki", None)];
    let views: [&[&str]; 3] = [
        &["--json"],
        &["--json", "--full"],
        &["--json", "--fields", "removed"],
    ];
    for flags in views {
        let with = finish_with(flags, REVOKED, rows.to_vec());
        let without = finish_with(
            flags,
            PLAIN,
            rows.iter().cloned().map(Plain::from).collect(),
        );
        assert!(with.out.contains("[]"), "{flags:?}: {}", with.out);
        assert_eq!(with.out, without.out, "{flags:?}");
    }
}
