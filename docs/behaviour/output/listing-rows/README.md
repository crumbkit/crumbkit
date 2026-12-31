# Listing rows

This page is part of [Listings](../listings/README.md).

## Rows that report a problem

A row type says which rows report a problem with
[`Row::PROBLEM`](../../../../crates/crumbkit/src/row.rs), which holds a
[`Problem`](../../../../crates/crumbkit/src/row/problem.rs).
`Problem::field` names the field that marks a problem, and its rustdoc says
which values report one. crumbkit-aliases' `AliasRow` names its `problem`
column, so `aliases list` exits with 1 while an entry of a source does not
work. A row type whose problem status is computed, such as a
status enum, uses `Problem::by` instead, with the function that decides and
the column that shows the status. crumbkit counts the rows that `PROBLEM`
marks. A caller asks one row with
[`RowReports::reports_problem`](../../../../crates/crumbkit/src/row/reports.rs),
which answers as `PROBLEM` decides.

- A run whose rows report a problem and that has no failure exits with 1, in
  `finish` for every result with rows and in a stream for the items it
  printed. A run with a failure exits as its first failure decides
  ([exit codes](../../failures/exit-codes.md)).
- A reader that closed the pipe early does not change the exit.
- The exit reads every row that the result holds, including rows that the
  output budget left unprinted. A listing from `Listing::from_all` or
  `Page::first_of` also counts the rows that its limit cut, so the exit and
  the note include a problem row that the page does not show. A listing
  from `Listing::new`, `Page::listing` or `Listing::uncounted` holds one
  page that the tool fetched, so crumbkit counts only that page's rows.
  When the source holds rows after that page, or `Listing::capped` marks
  the listing, each note names the rows it counts as fetched, as in
  `note: 1 of the rules fetched reports a problem, so the command exits with 1.`
  OUTPUT-3 puts the rows that report a problem first, so such a page from a
  source with a problem holds at least one of them.
- In text, a note on standard error counts the rows after the count line or empty
  note and before the tool's note:
  `note: 2 of the aliases report a problem, so the command exits with 1.` A
  run with a failure prints no such note.
- With `--json`, each row's own field holds the problem, so nothing new
  prints.

The [help pages](../../help/README.md) describe the `Problems:` line and what
`help exit-codes` says about this exit.

Why: ADR-0050, ADR-0212.

## Rows that report a warning

A row type says which rows deserve attention without failing the run with
[`Row::WARNING`](../../../../crates/crumbkit/src/row.rs), which holds a
[`Warning`](../../../../crates/crumbkit/src/row/warning.rs). `Warning::field`
and `Warning::by` work as `Problem::field` and `Problem::by` do.
[`RowReports::reports_warning`](../../../../crates/crumbkit/src/row/reports.rs)
is true when `WARNING` marks the row and `PROBLEM` does not, so a row counts
once, as its worse state.

- A run whose rows report only warnings exits with 0. The exit depends on
  problems alone.
- In text, a note on standard error follows the problem note and precedes
  the tool's note:
  `note: 2 of the skills directories report a warning.` It prints in
  `finish`, for a headed batch and for a stream, and not for a run with a
  failure. `Listing::from_all` counts the warning rows that its limit cut,
  and a page of a source that holds more rows names its rows as fetched, as
  the problem note does.
- With `--json`, each row's own column holds the state, so nothing new
  prints.
- The default text lists a row that reports a warning whatever
  `in_default_text` returns, so the note never counts a row that the text
  hides.
- OUTPUT-3 puts the rows that report a problem first, then the rows that
  report a warning, then the rest.
- `Warning::field` adds a `Warnings:` line to the leaf's help after the
  `Problems:` line.

Why: ADR-0245.

## A listing that lists only its problem rows

[`Document::only_problems`](../../../../crates/crumbkit/src/document.rs) on a
listing's document makes the default text list only the rows that
`Row::PROBLEM` or `Row::WARNING` marks, under the summary lines.

- Without `--json`, `--long` or `--fields`, the text prints the summary
  lines, the header and the rows that report a problem or a warning with
  their child lines. When no row reports either, standard output holds the
  summary lines alone, with no header.
- `--long` and `--fields` print every row, up to the 20 rows of text of a
  command with `--limit` and `--all`, and `--json` holds every row
  unchanged.
- The exit, the problem note, the count line, the tool's note, the `Next:`
  line and the empty note of a listing without rows do not change. No line
  counts the rows that the text left out. The count line counts every row of
  the listing, and the output budget's cut line counts the printed rows
  against the listing's total.
- The leaf offers `--long` even when its row type has no long columns.
  Its `-h` and `--help` print a line after the `Problems:` and `Warnings:` lines:
  `Rows: the default text lists only the rows that report a problem or a
  warning, and --long, --fields or --json lists every row.` The line leaves out a flag
  that the leaf does not offer.

Why: ADR-0138, ADR-0140, ADR-0245.

## Rows that the default text lists

[`Row::in_default_text`](../../../../crates/crumbkit/src/row.rs) lets a row
type choose which of its rows the default text of a listing lists. It
returns true for every row by default, so a row type that does not override
it prints every row. An adopter's cleanup command uses it so that a dry run
lists every item, and a real run lists only the items that need the
caller's own step.

- Without `--json`, `--long` or `--fields`, the text lists each row that
  reports a problem or a warning and each other row whose `in_default_text`
  is true. Such a row is always listed, so the notes never count a row that
  the text leaves out (OUTPUT-3). On a
  [listing that lists only its problem rows](#a-listing-that-lists-only-its-problem-rows),
  the text leaves out every other row, whatever the method returns.
- A tool puts the rows that the default text lists first, as it puts the
  rows that report a problem first (OUTPUT-3). A limit and the output
  budget's cut keep the first rows of the listing, so with this order
  neither hides a listed row behind rows that the text leaves out.
- `--long` and `--fields` print every row, up to the 20 rows of text of a
  command with `--limit` and `--all`, and `--json` holds every row
  unchanged. A list, a batch, a single row and a stream print every row.
- When the text lists no row, a listing with a summary line prints the
  summary line alone, and one without prints nothing on standard output.
  A listing that holds no rows keeps the rule of
  [a listing with no rows](../listings/README.md#a-listing-with-no-rows).
- The count line counts every row of the page up to the text's 20, as in
  ``3 of 5 items; `shelf items list --all` prints every one``, although the
  text listed one of them. The empty
  note prints only for a listing that holds no rows. No line counts the
  rows that the text left out. The output budget's cut line counts the
  printed rows against the listing's total.
- The help prints no `Rows:` line and offers `--long` only when the row type
  has long columns, because `parse` cannot know which rows the method will
  leave out before the handler runs. The command's about text says which
  views list every row.

Why: ADR-0157.

## A note for `--long`

[`Listing::long_note`](../../../../crates/crumbkit/src/listing.rs) sets the
lines that the text prints on standard error after the tool's note and
before the `Next:` line, under `--long` only, such as how the figures of
the rows were measured. The default text, `--fields` and the JSON document
leave it out.

[`Document::long_noted`](../../../../crates/crumbkit/src/document.rs)
declares the long note on the listing's document, because `parse` decides
from the document which view flags a leaf offers before the handler runs.

- The leaf offers `--long` even when its row type has no long columns, and
  `finish` accepts it by the same rule. A row type with long columns
  offers `--long` without the declaration, and its long note prints all
  the same.
- Its `-h` and `--help` print a line after the `Rows:` line:
  `Long note: --long prints a note on standard error.`
- A row type that sets `Row::WHOLE` and names no columns offers no
  `--long`. `--json --long` prints the same document as `--json`, and
  for a row type that sets `Row::WHOLE` or a document without the
  envelope it also writes a note that `--long` adds nothing
  ([rows printed whole](../shapes/README.md#rows-printed-whole)).

Why: ADR-0139.
