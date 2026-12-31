# Failures

This page covers how a tool reports a failure: the `Failure` trait, codes and
their spelling, [recoveries and alternatives](recoveries/README.md), fields,
quoting input, refused command lines, codes learned at run time, unclassified
errors and the `miette` feature. Other pages here cover
[deriving `Failure`](derive.md),
[source excerpts and failure readers](excerpts-and-readers.md) and
[exit codes](exit-codes.md).
[`Failure`](../../../crates/crumbkit/src/failure.rs),
[`Code`](../../../crates/crumbkit-codes/src/code.rs) and
[`crumbkit::codes`](../../../crates/crumbkit/src/codes.rs) describe the items
themselves.

## The failure model

A tool's error types implement `Failure` beside `std::error::Error`, which
adds a stable code, a recovery and an optional url. The failure's `Display`
and its `source()` chain give the message and the causes, and Debug
formatting never reaches the output.

A failure whose reasons sit side by side, such as one finding for each invalid
item, returns them from `Failure::causes`, one sentence each, in order. The
default is an empty list. Text prints one `cause:` line for each listed cause
after the `cause:` lines of the `source()` chain, and the failure document
holds them under `causes` ([the failure document](../schemas/README.md#the-failure-document)).
A tool lists its reasons here, with no chain of error sources built for them. A reason with its own labels is a miette `related` diagnostic, and
a reason that is a value is a field. `miette::Report` lists no causes.
`#[failure(causes = EXPR)]` derives the method ([deriving Failure](derive.md)).

[`Error`](../../../crates/crumbkit/src/failure.rs) holds any failure, so
`?` works across a tool's error types. It has no context methods. `finish`
accepts a `Failure` or an `Error` through the sealed `AsFailure` trait,
because `Error` cannot implement `Failure`. A tool writes each `impl Failure`
by hand or [derives it](derive.md).

A failure prints as text on standard error, or as one failure document with
`--json` ([output](../output/README.md#standard-output-and-standard-error)).

Why: ADR-0001, ADR-0244.

## Recoveries and alternatives

A failure's recovery and alternatives, and the kinds of step they take, are on
the [recoveries page](recoveries/README.md).

Why: ADR-0001, ADR-0252.

## Fields

A failure names the values at fault through `Failure::fields`, such as the id
of a missing book, so a program reads the value without parsing the message.
A field name is one or more lowercase ASCII letters, digits and underscores.
`finish` leaves out a field whose name breaks the rule or repeats an earlier
name, so a wrong name never fails a run that has already failed. A field's
value can be a list, an object or null as well as a scalar
([schemas](../schemas/README.md)). A tool's own field shapes are a
[declaration](../adoption/declarations.md) that needs no opt-out.

Why: ADR-0001, ADR-0007, ADR-0081.

## Reviewed sentences

A failure can return a fixed sentence, reviewed by a person and safe to show
to anyone, through `Failure::sentence`. The sentence is static
text, so no value from the run reaches it, and the default is `None`.
`Error::sentence` returns the sentence of the failure inside. The JSON failure
document holds it under `sentence` when the failure has one, and the text form
keeps printing the message. The document keeps the id `<tool>/failure/v1`,
because the property is optional. [Deriving Failure](derive.md) says how
`#[failure(reviewed)]` makes a missing sentence a compile error.

Why: ADR-0001, ADR-0007, ADR-0226.

## Quoting input

A person can write a secret, such as an `op://` reference, where a name
belongs, so a failure must not quote untrusted input as written:

- A checking constructor's error holds no part of its input.
- A message names untrusted input through
  [`Quoted`](../../../crates/crumbkit/src/quoted.rs), or `QuotedPath` for a
  path. Each prints it in backticks when it is name-shaped and
  `(not quoted)` otherwise. Name-shaped text is 1 to 32 bytes of lowercase
  ASCII letters, digits, `-`, `_` and `.`, or of uppercase ASCII letters,
  digits and `_`. A path prints when it holds at most 104 bytes and each name
  is name-shaped. `Debug` matches `Display`, and the JSON form is the text or
  null. A one-case token of at most 32 bytes, such as an uppercase access key
  id, still prints.
- A parsed name type whose rule admits only name-shaped text may print
  itself.
- [`Refused::withhold_typed`](../../../crates/crumbkit/src/parse/refused.rs)
  prints a refused command line without the typed words.

Why: ADR-0263, ADR-0266.

## Debug-build warnings

A build with debug assertions writes one `warning:` line on standard error
before a failure for each field that `finish` leaves out, and for each
`Recovery::Run` or `Recovery::Terminal` call of its recovery or alternatives
that does not render, with the reason. A tool's own tests then see the
mistake, and `check_recoveries` fails on the line. A release build writes no
such line, and no other output differs between the two builds.

Why: ADR-0001.

## Codes

[Codes](codes/README.md) has its own page: codes and their spelling, the tool's name and codes learned at run time.

## Refused command lines

[Refused command lines](refused-command-lines/README.md) has its own page.

## The `miette` feature

The optional `miette` feature lets a failure that implements
`miette::Diagnostic` show its labels, and crumbkit draws them itself
([source excerpts](excerpts-and-readers.md#source-excerpts)). The JSON document also holds the
diagnostic's related diagnostics and a source excerpt for each label. The
code, the recovery and the url still come from `Failure`.

With the feature, a `miette::Report` converts into `Error` with the code
`<tool>::report::unchecked`
([`report`](../../../crates/crumbkit-codes/src/report.rs)), so `?` works on a
`miette::Result`. The code tells the caller only that the failure was not
classified, so a tool that wants its own failure back calls
`report.downcast` before converting.

A diagnostic's own `code()` does not become the failure code. miette's code is
text that the diagnostic decides at run time, and a code that `Failure::code`
returns is a declared `Code<'static>` that a `CODES` list can name. The
failure's message ends with the diagnostic's code in parentheses. A tool that
wants its own code on a miette failure downcasts the report to its own
diagnostic type and returns a typed failure that declares the code.

Why: ADR-0001, ADR-0016.

## Unclassified errors

[`Error::unclassified`](../../../crates/crumbkit-codes/src/unclassified.rs)
holds any `std::error::Error` or message with the code
`<tool>::report::unchecked` and a `Recovery::None`. A tool that uses an
error library such as anyhow therefore reaches `finish` without a
dependency of crumbkit on that library. The tool downcasts to its own
failure types first, because boxing the library's error hides the type
inside. The code is `codes::REPORT_UNCHECKED` in `codes::ALL`, so
`check_recoveries` follows a chain through it.

Why: ADR-0001.
