# crumbkit-test

crumbkit-test checks a clap tool against crumbkit's conventions from an
ordinary `#[test]`. Each check runs on its own, collects every problem it
finds and fails the test with all of them, so a tool turns checks on one at
a time.

## Adding it

A tool adds crumbkit-test as a dev-dependency:

```toml
[dev-dependencies]
crumbkit-test = "0.4"
```

## Every check at once

A tool built with crumbkit declares one [`Suite`] that holds the checks'
inputs. [`conventions!`] expands it to one named `#[test]` for each [`Check`],
so a new check reaches the tool with no edit:

```rust,no_run
use clap::Command;
use crumbkit::Tool;
use crumbkit_test::{Check, Examples, Suite};

// In an integration test, the binary is `env!("CARGO_BIN_EXE_shelf")`.
const SUITE: Suite<'_> = Suite::new(|| (Command::new("shelf"), Tool::new()))
    .examples(Examples::new("/path/to/shelf", "tests/golden/examples"))
    .skip(Check::CommandReference, "The commands come from the caller's files.");

crumbkit_test::conventions!(SUITE);
```

A check whose input is missing fails and names the input, unless `.skip`
gives a reason, and the opt-out report lists the reason. A tool may still call
each `check_*` function below by hand.

## Checks for any clap tool

These checks read a `clap::Command`, so a tool that parses with clap alone
can run them without crumbkit's runtime:

```rust
use clap::{Arg, ArgAction, Command};
use crumbkit_test::{Budgets, Pages};

let tool = Command::new("shelf").subcommand(Command::new("books").subcommand(
    Command::new("list").arg(
        Arg::new("author").long("author").value_delimiter(',').action(ArgAction::Append),
    ),
));

crumbkit_test::check_filters(&tool, &[]);
crumbkit_test::check_names(&tool, Pages::clap(), &[]);
crumbkit_test::check_help_sizes(&tool, Pages::clap(), &Budgets::new());
```

- Names: [`check_names`] and [`check_grammar`], which take
  [`Pages::clap`] in place of a tool record.
- Arguments: [`check_listings`] and [`check_filters`].
- Help pages: [`check_help_sizes`] with [`Budgets`], [`check_help_goldens`],
  and [`check_path_weights`] with [`PathBudgets::help_only`], each reading
  clap's pages through [`Pages::clap`].

A check that takes opt-outs accepts `&[]`, or an [`Allow`] with a reason
for each [`Rule`] the tool skips. A [`Budget`] sets one command's budget
with a reason.

## Checks for tools built with crumbkit

These checks read the tool record, failure codes or crumbkit's output:

- Effects: [`check_effects`].
- The tool record: [`check_help`] and [`check_exit_codes`].
- Help pages: the checks above with [`Pages::rendered`] or
  [`Pages::binary`], and [`PathBudgets`] with the example golden files.
- Example output: [`check_examples`] with [`Examples`], and
  [`example_golden_name`]. `Examples` sets each run's working directory or
  fresh fixture, and its XDG fixture.
- The output budget: [`check_output_budget`] ([output budget docs]).
- The command reference: [`check_command_reference`] ([command reference docs]).
- Recoveries: [`check_recoveries`] with [`Recoveries`], [`check_twin`], and
  [`check_twins`] with [`Twins`]. A [`Failing`] is one failing command line,
  a [`Twin`] pairs it with an accepted line, and [`Unprovoked`] names a code
  that no test can provoke. [`RuntimeFailing`] and [`RuntimePlace`] build
  command lines read at run time, and a [`FailureReader`] reads failures
  printed in a tool's own shape.
- JSON documents: [`check_schema_goldens`], [`check_released_shapes`],
  [`check_document_ids`] and [`check_mounts`].
- Printed command lines: [`check_shell_words`].
- Opt-outs: [`check_opt_outs`] pins a tool's opt-outs and budgets, with
  their reasons and costs, in golden files.
- Child processes: [`check_process_starts`] reads the package's source
  (KIT-9).
- Readers of another tool's documents: the off-by-default `contracts`
  feature checks a reader's fixtures against the producer's pinned schemas
  and probes the reader for absent or null fields read as zero.

The [checks docs] describe checks, the [opt-outs docs] describe
opt-outs, the [schema commands docs] describe the document checks, and the
[golden files docs] describe how golden files work. [ADR-0025] records why
these checks exist.

Licensed under either of Apache License, Version 2.0 or MIT license at your
option.

[`Suite`]: src/suite.rs
[`Check`]: src/suite/check.rs
[`conventions!`]: src/suite/check.rs
[`check_command_reference`]: src/reference.rs
[`Allow`]: src/allow.rs
[`Rule`]: src/allow/rule.rs
[`Budget`]: src/budget.rs
[`Failing`]: src/recoveries.rs
[`Twin`]: src/twins/coverage.rs
[`Unprovoked`]: src/recoveries/unprovoked.rs
[`RuntimePlace`]: src/recoveries/runtime/place.rs
[`check_opt_outs`]: src/opt_outs.rs
[`check_names`]: src/names.rs
[`check_grammar`]: src/grammar.rs
[`check_effects`]: src/effects.rs
[`check_listings`]: src/listings.rs
[`check_filters`]: src/filters.rs
[`check_help`]: src/help.rs
[`check_exit_codes`]: src/exits.rs
[`check_help_sizes`]: src/sizes.rs
[`Budgets`]: src/sizes.rs
[`check_help_goldens`]: src/goldens.rs
[`Pages::clap`]: src/pages.rs
[`Pages::rendered`]: src/pages.rs
[`Pages::binary`]: src/pages.rs
[`PathBudgets::help_only`]: src/weights.rs
[`check_path_weights`]: src/weights.rs
[`PathBudgets`]: src/weights.rs
[`check_examples`]: src/examples.rs
[`Examples`]: src/examples/settings.rs
[`example_golden_name`]: src/examples.rs
[`check_output_budget`]: src/output_budget.rs
[`check_recoveries`]: src/recoveries.rs
[`Recoveries`]: src/recoveries.rs
[`check_twin`]: src/twins.rs
[`check_twins`]: src/twins.rs
[`check_process_starts`]: src/process_starts.rs
[`Twins`]: src/twins.rs
[`RuntimeFailing`]: src/recoveries/runtime.rs
[`check_schema_goldens`]: src/schemas.rs
[`check_released_shapes`]: src/released.rs
[`check_shell_words`]: src/shells.rs
[`check_document_ids`]: src/documents.rs
[`check_mounts`]: src/documents.rs
[ADR-0025]: ../../docs/decisions/api/help/checks/0025-help-checks.md
[output budget docs]: ../../docs/behaviour/output/budget/README.md
[command reference docs]: ../../docs/behaviour/help/reference.md
[checks docs]: ../../docs/behaviour/checks/README.md
[opt-outs docs]: ../../docs/behaviour/adoption/opt-outs.md
[schema commands docs]: ../../docs/behaviour/schemas/commands.md
[golden files docs]: ../../docs/behaviour/checks/golden-files.md
