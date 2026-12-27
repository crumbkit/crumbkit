# Listings

This page covers a command that may show fewer rows than matched: its paging
flags, the lines that describe its result, a listing with no rows, a listing
without a total, a listing from a capped source, the upper bound on
`--limit`, the exit of a result whose rows report a problem, a listing
that lists only those rows, and a row type that chooses which of its rows
the default text lists.

## Paging flags and the listing

A command that may show fewer rows than matched flattens
[`Page`](../../../../crates/crumbkit/src/page.rs), so the paging flags belong to
that command and its `--help` shows its own default limit. The command
returns a [`Listing`](../../../../crates/crumbkit/src/listing.rs). The
rustdoc of both types describes how a handler builds a counted page, an
uncounted page, or a listing from rows already in memory.
`Listing::total` returns a `Total`: `Exact` for a counted listing,
`AtLeast` for a capped one and `Unknown` for an uncounted one.

Why: ADR-0016, ADR-0210.

## The lines that describe a listing

When the text of a listing shows fewer rows than its total, or leaves out
rows that the tool did not count, a count line directly after the last row
says how many it shows, the total and the command that prints the rest, such
as ``4 of 6 books; `shelf books list --all` prints every one``. crumbkit owns
the wording, and the tool supplies only the description. The command is the
caller's own command line with `--all` in place of any `--limit`, or with
`--all` added. A word that a message would not quote, as `Quoted` and
`QuotedPath` decide, prints as `(not quoted)`, so a secret that the caller
typed by mistake never reaches the line. A listing without a description
leaves out the noun, as in ``4 of 6; `…` prints every one``. After a typed
`--all`, the line stops before the command, as in `2 of 8 books`.

When the command takes `Page`'s `--limit` and `--all` and the caller typed
neither, the text prints at most 20 rows, or the page's own default when
that is smaller, and the count line counts the rest. A command without
them prints every row, because its caller has no `--all` to ask for more.
The default of `--limit` stays 25 unless the command names another, and `--json` keeps every row of the page, so a script that reads
JSON sees the same rows as before. The help of `--limit` reads `Print at
most this many rows; without it, text prints at most 20`.

A listing may carry a summary, a note, a [long note](#a-note-for---long)
and any number of [next steps](#next-steps). The
summary prints its `Display` above the table on standard output, and the
JSON document holds it under `summary`. Each line feed in the text ends a
line, so a summary can print several lines, such as a few counts, and a
final line feed adds no empty line. Each line escapes its other control
characters, its Unicode format characters and the line and paragraph
separators, U+2028 and U+2029, as a table cell does, so `\t`
and `\u{1b}` print as those escapes. A summary whose `Display` writes no
text prints no line, so the header is the first line, and the JSON
document still holds it. A summary that writes only spaces still prints
its line. The output budget counts every summary line. The notes print in
text only, and the next steps print in text and under `next` in the JSON
document ([next steps in JSON](#next-steps-in-json)).

On standard output, the text order is the summary, the header and the rows.
On standard error, it is the count line or the empty note, the note of the rows
that report a problem, the tool's note, the long note under `--long`, the
lines of each next step and the dry-run line.
[Output](../README.md#standard-output-and-standard-error) describes how these
lines reach standard error.

A [batch and a prose result](../shapes/README.md) carry the tool's note in
the same way, through `Batch::note` and `Prose::note`, and it prints in the
same place in this order. A list of rows, such as a `Vec`, has no note.

Each of these notes is [`Lines`](../../../../crates/crumbkit/src/lines.rs). A
string is one line, and a line feed in it prints as `\n`. `Lines::new` with a
`Vec` or an array of strings prints one line for each item, an empty item prints a blank line,
and an empty list prints nothing. Each line, and the description, prints its
characters as a table cell does. A line that starts with a label that crumbkit
prints, `Next:`, `error:`, `usage:`, `key:`, `cause:`, `at:`, `help:`, `code:`
or `url:`, prints after `note: `.

Why: ADR-0016, ADR-0050, ADR-0077, ADR-0142, ADR-0158, ADR-0268, ADR-0271,
ADR-0310.

## A listing with no rows

A listing with no rows and no more rows prints its header on standard output
and a note on standard error in text, such as `note: no books match`. A
listing that has a summary and holds no rows to print prints the summary
lines in place of the header, so standard output holds the summary alone,
as it does for a
[listing that lists only its problem rows](#a-listing-that-lists-only-its-problem-rows)
when no row reports one. This holds with `--long` and `--fields` too. A
summary whose `Display` writes no text prints no line, so that listing
prints its header. This
holds for a counted listing whose total is 0 and for an uncounted listing,
which has no total. The default wording is `no {description} match`, from
`Listing::described`, or `no rows match` for a listing without a
description.
[`Document::when_empty`](../../../../crates/crumbkit/src/document.rs) sets
the document's own wording in one line. `self usage` prints
`note: the usage log holds no findings`.

- A page that holds no rows from a total above 0 prints the count line in place
  of the note, and its summary in place of the header when it has one.
- A listing that the output budget cut to no rows prints the cut line and no
  note ([budget](../budget/README.md#listings-and-lists)).
- With `--json`, the listing's document is unchanged: `data` is `[]`,
  `total` is 0 and `truncated` is false. An uncounted listing's document
  leaves out `total`. A listing printed without the
  envelope prints `[]`.
- A list of rows, such as a `Vec`, prints no note.
- A stream prints its own empty note ([streams](../streams.md#notes)).

The [usage log](../../usage-log/README.md) marks a run whose listing or stream
printed the note.

Why: ADR-0050, ADR-0087, ADR-0153.

## A listing without a total

A tool whose source cannot be counted cheaply, such as a remote API that
pages its answers or a log that grows while it is read, builds its listing
with `Listing::uncounted` or `Page::uncounted`. The reading example's
`entries list` reads its file line by line this way.

- The JSON document never holds `total`, whether or not more rows exist and
  whatever left rows out: the output budget, the page's limit or the tool.
  Every listing's JSON Schema marks `total` as optional.
- A page that holds every row of its source, as with `--all`, has
  `"truncated": false` and prints no count line, unless the output budget
  cut it. A cut page has `"truncated": true` and prints the cut line.
- While more rows exist, the count line gives no total and keeps `--all` as
  the next step:
  ``4 books, and more match; `shelf entries list --all` prints every one``.
  It says `rows` when the listing has no description.
- The output budget's cut line of such a listing also gives no count, as in
  `Showing 812 books, because output stops at 1048576 bytes.`
- When the count line or the cut line of such a listing shows one row, it
  names the row with the phrase that `Listing::singular` sets, as in `1
  book, and more match`. A listing without one names the row with its
  description, or as `row` when it has no description. A counted listing's
  count line reads `1 of 6 books` and needs no singular.
- A page with no rows and more rows after it prints the count line and no empty
  note, as a counted page with no rows from a total above 0 does. A page
  with no rows and none after it prints the empty note, and its JSON
  document leaves out `total`.

Every listing's document holds `truncated`, which is true when `--limit`, the
output budget, an uncounted source or a capped source left rows out, and false when `data`
holds every row. `cut` says that the budget was the cause and names the
budget, so a listing with `cut` also holds `"truncated": true`. A list has no
`truncated`, because only the budget shortens a list, and `cut` marks that.
The [usage log](../../usage-log/README.md) marks a run whose listing left rows
out.

Why: ADR-0050, ADR-0087.

## A listing from a capped source

A tool that reads only part of its source, such as the newest 100 records
of a store that holds more, builds its listing with `Listing::new`,
`Listing::from_all`, `Page::listing` or `Page::first_of` from the rows it
read, and calls `Listing::capped(true)` when its read left older rows
unread. The listing's total then counts the rows that the tool read, and
the source holds more beyond them. `Listing::capped(false)` changes
nothing, and so does `Listing::capped` on a listing from
`Listing::uncounted`, which has no total.

- The JSON document leaves out `total` and holds `"truncated": true`,
  because the tool has no exact total. No other field marks the cap.
- While the text shows fewer rows than the tool read, the count line gives
  the rows read as a lower bound and says how many rows `--all` prints:
  ``20 of at least 100 records; `shelf records list --all` prints 100 of
  them``, and without a description ``20 of at least 100; `…` prints 100 of
  them``.
- When the text shows every row that the tool read, as with `--all`, the
  count line reads `100 records, and more match` and names no command,
  because `--all` prints nothing more. One row takes the singular, as in
  `1 record, and more match`, and a listing without a description says
  `rows` or `row`.
- The tool's note, summary and `Next:` line print as for any listing.
- The output budget's cut line gives no count, as for a listing without a
  total: `Showing 812 records, because output stops at 1048576 bytes.`
- The [usage log](../../usage-log/README.md) marks the run as one whose
  listing left rows out.

Why: ADR-0087, ADR-0130.

## An upper bound on `--limit`

`Page<N, MOST>` takes an optional second constant, the most rows that
`--limit` takes. It defaults to `usize::MAX`, which means no bound. shelf's
`books list` uses `Page<4, 100>`.

clap refuses a larger value as it parses the command line. The refusal has the
code `<tool>::cli::usage` and the exit code of a refused command line, 2 unless
the tool record lists another exit for it ([refused command
lines](../../parsing/README.md)). Its fields are `argument`, `value` and `most`,
the bound as an integer. The refusal's recovery runs the caller's own words with
`--limit N` replaced by `--all`, so the caller's filters stay. Its alternative
runs the same words with `--limit MOST`. A `--limit` spelled through an alias
that the tool adds falls back to the `-h` recovery.

Every refused `--limit` value states the range that `--limit` takes, in the
same sentence for a value above the bound, 0, a word and a negative number.
On shelf's `books list` the refusal of `--limit 0` reads `invalid value '0'
for '--limit <N>': --limit takes a whole number from 1 to 100`. A page
without a bound says `--limit takes a whole number of at least 1`, or names
`usize::MAX` as the top of the range for a number too large for `usize`. On
a page with a bound, a number too large for `usize` counts as above the
bound and gets the `--all` recovery. Any other value below the range or
that is not a whole number keeps the `-h` recovery of a refused command
line. clap reads `--limit -1` as the flag `-1` and refuses it as an
unexpected argument, so only `--limit=-1` reaches the range sentence.

The help of a bounded `--limit` reads `Print at most this many rows, up to
100; without it, text prints at most 4` on shelf's `books list`, and the
page's JSON Schema gives the limit a `maximum`. The count line does not name
the bound, because the help does. `Listing::bounded` no longer changes the
listing.

Why: ADR-0050.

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
  [a listing with no rows](#a-listing-with-no-rows).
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

## Next steps

A listing names each of its next steps with
[`Listing::step`](../../../../crates/crumbkit/src/listing.rs), which adds a
[`Step`](../../../../crates/crumbkit/src/step.rs): a sentence and the
commands that carry it out. The sentence prints its characters as a table cell
does. The text prints each step on standard error
after the notes, in the order added, as `Next: {sentence}` followed by each
command indented by two spaces:

```text
Next: Commit the shelf, then list the books.
  git commit -m 'Add books'
  shelf books list
```

- `Step::call` adds a command of the tool as a `Call`, which renders
  against the tool's command tree. A step with a call that does not
  resolve is left out whole, and the exit does not change. When the command
  line holds a character that the text escapes, the text leaves the step out
  and JSON keeps it. After the last step, the text then prints `1 next step is
  only in --json.`, or `2 next steps are only in --json.` for two. A document
  without the envelope prints no such line, because its JSON holds no steps.
- `Step::run` adds a command of another program, named through a
  `Program` that the tool declares once as a constant, such as
  `const GIT: Program = Program::new("git");`. `Program::new` panics, and
  stops the build in a constant, unless the name is one word of ASCII
  letters, digits, `-`, `_`, `.` and `+` starting with a letter or a
  digit. Each argument prints as a literal word, quoted for a shell
  when it would be split or expanded. A step with an argument that holds
  a control character, a Unicode format character or a line or paragraph
  separator, U+2028 or U+2029, is left out whole.
- A step without commands prints its `Next:` line alone.

Why: ADR-0155, ADR-0207, ADR-0268, ADR-0271.

## Next steps in JSON

A listing's JSON document holds its next steps under `next`, after
`summary` and before `cut`, in the order the text prints them. Each step
holds its sentence as `text` and its commands under `commands`. Each
command is `{"call": ...}` for the tool's own command or `{"run": ...}` for
another program's, holding the line that the text prints. shelf's
`books list --json` ends with:

```json
"next":[{"text":"Show books by id, up to 100 in one call.","commands":[{"call":"shelf books show <ID>..."}]}]
```

- A step with a call that does not resolve, or with an argument of another
  program that holds a control character, a Unicode format character or a line
  or paragraph separator, is left out of `next` as it is left out of the text.
- A step whose own call holds such a character stays in `next`, and the text
  leaves it out.
- A step without commands holds `"commands": []`.
- A document whose listing has no step left holds no `next` key.
- A listing that the output budget cuts keeps the same `next`, as its text
  keeps its `Next:` lines, and the budget counts the bytes of `next`.
- A document without the envelope has no `next`.
- Every listing's JSON Schema has the optional `next` property, and the
  documents keep their `v1` ids.

Why: ADR-0167, ADR-0207, ADR-0268.
