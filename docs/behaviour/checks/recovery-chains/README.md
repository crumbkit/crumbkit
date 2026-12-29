# Recovery chains

[`check_recoveries`](../../../../crates/crumbkit-test/src/recoveries.rs) runs
command lines that fail and follows the recoveries that their failures
print, so an agent that follows a recovery reaches somewhere new. This page
states the rules of the check. The rustdoc of `check_recoveries`,
[`Recoveries`](../../../../crates/crumbkit-test/src/recoveries.rs) and
[`Failing`](../../../../crates/crumbkit-test/src/recoveries.rs) gives the API.

## Starts and steps

The tool's test lists the command lines that fail, each with the code it
fails with. The check follows each `run` and `terminal` recovery and
alternative that the failures print, up to 3 steps after the start by default, which
`Recoveries::steps` changes. A run that prints several failures, such as a
batch, starts one branch for each. A start passes when any of its failures
carries its code, because a batch reports every id that failed. A start
whose code the tool does not declare and crumbkit does not own fails the
check without running, whatever the code's component.

A step fails the check in these cases:

- The parser refuses the step.
- The step fails with the code of the failure it follows, or of any earlier
  failure of its chain, because an agent that follows the recovery would
  meet a failure it has already seen. An opt-out from `Rule::SameCode`,
  id `recoveries/same-code`, names the command that such a step runs, and
  marks a step that a person or an agent must complete by hand first.

The check treats a `terminal` step as a `run` step, so the call must resolve
and the check runs it without a person. A `terminal` step that holds a
placeholder fails the check, even when a field of the failure could fill it,
because a terminal runs the call exactly as it prints. A quoted literal such as
`'<draft>'` is a value and is no placeholder. A step that waits for a person, such
as one that opens an editor, needs an opt-out from `Rule::Recoveries`, id
`recoveries/follow`, that names the command.

A `program` step names a command of another program. The check writes
`program` and its line in the report, does not run it, and ends the branch,
because crumbkit cannot know the other program's usage.

An `after` step runs its call as a `run` step, or ends the branch at a `retry`. Failing with the offering failure's code is no problem.

A failure with one of the tool's declared codes that offers no `run`,
`terminal`, `program`, `after`, `retry` or `hint` step fails the check, at the start and after any step,
because an agent that reads it has nothing to act on. A `none` step with a
reason counts as no next step. An opt-out from `Rule::NextStep`, id
`recoveries/next-step`, that names the failing command declares the
exception that the [failure model](../../failures/README.md) allows.

A failure with a declared code fails the check when a hint, the repair of an
`after` step or a `none` reason writes the tool's name and then a visible
subcommand or its alias, such as "run `shelf books list`", because nothing
tests a command written as text. Backticks, quotes
and punctuation around a word do not count, so "run shelf again" passes.
Options may come between the tool's name and the subcommand, such as "run
`shelf -C dir books list`" or "shelf --format=json books". An option that
the tool declares as taking a value also takes the next word, unless its
value is in the same word; an option the tool does not declare takes no
value, so "run shelf --books to see more" passes. The tool's name matches
whatever its case, so "Shelf books list" at the start of a sentence fails,
while a subcommand's name and aliases match only exactly.
`Recovery::Run(Call)` or `Recovery::after(repair, Then::Run(call))` replaces
the text, or an opt-out from `Rule::ProseCommand`, id
`recoveries/prose-command`, names the failing command.

## Values only in the message

A failure with a declared code fails the check when its message holds a
value that the caller gave, or a path, that none of its fields carries,
because an agent reading `--json` would have to take the value out of the
English. The check first takes out of the message each whole-word
appearance of a text or a number that a field holds, at any depth of lists
and objects, so a field's path with spaces, or `books.toml:12` beside a
`file` and a `line` field, passes. A path separator does not end a word.
It then looks for two kinds of value as whole words:

- each value on the failing command line: every word after the command
  path that is not a flag's name, and each flag's value, except a value of
  an argument with a fixed set of values, such as `--format json`;
- each path: a word that starts with `/`, `./`, `../` or `~/` (on Windows
  also `.\` or a drive), or that holds a separator and ends in a file
  extension. A URL is no path, and neither is `and/or`.

`Failure::fields`, or `field(name = ..)` in `#[derive(Failure)]`, adds the
field. An opt-out from `Rule::MessageValue`, id `recoveries/message-value`,
names the failing command. A failure whose `FailureReader` passes no
message with `ReadFailure::with_message`, or that the check reads only
from a `code:` line, fails the same rule, so the rule is never skipped in
silence. The message of one of crumbkit's own codes is not read.

The check cannot see a relative path with no extension, such as
`src/books`, or a number or name that the tool computes, such as a count.
A value in another form than its field, such as an absolute path beside a
relative field, fails. So does a caller's value that appears by chance,
such as `1` in "1 file was skipped", so a test does better with values
longer than one character.

A failure from a run that writes crumbkit's warning about a recovery that
does not render is not reported again as a dead end. A code that the tool
does not declare and crumbkit does not own ends its chain, and the report
counts such codes. crumbkit owns its own codes, the codes that the tool record
prints in place of them, and the codes of its add-on crates, such as crumbkit-child's
`<tool>::child::not_found`. The tool's output names the tool in each of
these codes, so the check follows a code in the tool's component that the
tool does not declare only when it is one of these codes spelled with the
tool's name. Any other undeclared code in the tool's component fails the
check, such as `shelf::books::lost` beside `shelf::books::not_found`, or
`shelf::cache::stale` and `shelf::cli::bogus`.

A printed code is in a declared code's component when it begins with that
component and `::`, such as `shelf::`, and has more text after it.

Every declared code is provoked by a chain or listed in `Unprovoked`; see
[Code coverage](../coverage/README.md).

Why: ADR-0053, ADR-0001, ADR-0079, ADR-0177.

## Runs of a chain

The runs of one chain share fresh XDG directories, so a step sees what the
earlier runs wrote. Each start
and step runs in the working directory, standard input and XDG fixture that
[End-to-end checks](../end-to-end.md#isolation-of-each-run) describes.

`Failing::env` sets or removes environment variables for every run of the
chain, for a failure that the environment provokes. Its entries win over
`Examples::env` and the fresh XDG directories, and the report names the
start with them, such as `tool books list (with DEPTH=1)`.

Why: ADR-0053, ADR-0005.

## Placeholders

A placeholder in a step, such as `<ID>...` or `<path>`, takes the first
value of three sources:

1. the chain's own `Failing::values`;
2. a field of the failure that offers the step;
3. the shared `Recoveries::values`.

- A table value matches the placeholder's name exactly, case included,
  because a tool may write its placeholders in either case.
- A field matches with capitals lowered and `-` read as `_`, because field
  names are always lowercase and clap writes its placeholders in capitals.
- A null, list or object field fills no placeholder, because an agent cannot
  pass JSON as one word of a command line. The next source fills it, or the
  check reports the placeholder without a value.
- A placeholder can sit anywhere in a word, so `<plugin>.<capability>`
  fills two placeholders and keeps the `.`. A `<` that starts no
  placeholder stays literal text.
- The fields come with the failure that the check reads: those that the
  tool's reader returns in its `ReadFailure`, or the `fields` of
  crumbkit's failure document. The code, steps and fields therefore always
  belong to one failure.

Each placeholder that a field fills is a finding of `Rule::FieldValue`, id
`recoveries/field-value`, and the report shows it under the step. An agent
that follows such a recovery must copy the value itself, while a recovery
built with `Call::value` carries it. A tool that cannot carry the value
opts out with an `Allow` that names the command whose failure printed the
recovery. A start's own value that wins over a field is no finding.

Why: ADR-0053.

## Steps that take every value of a field

A step that runs with every value of a list field, such as the `all` step
of a batch's [over-budget failure](../../output/budget/README.md), runs once
with every value of the field, each as its own word, in place of the first
word that is one placeholder, such as `<ID>...`. That fill is no finding,
because the step names the field its values come from. A field that is
missing or holds no value fails the check.

When the run with every value fails again with the same code and its
failure's field holds fewer values than the run was given, the step is no
`Rule::SameCode` finding, because the run answered some keys and the chain
makes progress. A run that leaves as many values as it was given is a
finding, because the agent learns nothing new.

Why: ADR-0053, ADR-0046.

## Reading a step's words

The check reads a step's words with its own `split`, which reads single and
double quotes as a POSIX shell does and refuses a `$` or a backtick between
double quotes. A tool therefore need not re-quote its hints with
`help::quote`.

Why: ADR-0053.

## The golden file

The check pins the chains, codes and outcomes in the golden file
`recoveries.txt`, without messages, so a changed recovery shows in review.
[Golden files](../golden-files.md) describes how it is updated.

Why: ADR-0053, ADR-0004.
