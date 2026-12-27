// The crate docs are the README, so its example runs as a doctest. The README
// links to files in the repository, which work on GitHub. The definitions below
// come first, so rustdoc uses them for the same labels (ADR-0013).
//! [`Suite`]: crate::Suite
//! [`Check`]: crate::Check
//! [`conventions!`]: crate::conventions
//! [`Allow`]: crate::Allow
//! [`Rule`]: crate::Rule
//! [`Failing`]: crate::Failing
//! [`Twin`]: crate::Twin
//! [`Unprovoked`]: crate::Unprovoked
//! [`RuntimePlace`]: crate::RuntimePlace
//! [`RuntimeFailing`]: crate::RuntimeFailing
//! [`check_opt_outs`]: crate::check_opt_outs
//! [`check_names`]: crate::check_names
//! [`check_grammar`]: crate::check_grammar
//! [`check_effects`]: crate::check_effects
//! [`check_listings`]: crate::check_listings
//! [`check_filters`]: crate::check_filters
//! [`check_help`]: crate::check_help
//! [`check_exit_codes`]: crate::check_exit_codes
//! [`check_help_sizes`]: crate::check_help_sizes
//! [`Budgets`]: crate::Budgets
//! [`Pages::clap`]: crate::Pages::clap
//! [`Pages::rendered`]: crate::Pages::rendered
//! [`Pages::binary`]: crate::Pages::binary
//! [`PathBudgets::help_only`]: crate::PathBudgets::help_only
//! [`Budget`]: crate::Budget
//! [`check_path_weights`]: crate::check_path_weights
//! [`PathBudgets`]: crate::PathBudgets
//! [`check_help_goldens`]: crate::check_help_goldens
//! [`check_schema_goldens`]: crate::check_schema_goldens
//! [`check_released_shapes`]: crate::check_released_shapes
//! [`check_document_ids`]: crate::check_document_ids
//! [`check_mounts`]: crate::check_mounts
//! [`check_examples`]: crate::check_examples
//! [`check_output_budget`]: crate::check_output_budget
//! [`Examples`]: crate::Examples
//! [`FailureReader`]: crate::FailureReader
//! [`example_golden_name`]: crate::example_golden_name
//! [`check_command_reference`]: crate::check_command_reference
//! [`check_recoveries`]: crate::check_recoveries
//! [`Recoveries`]: crate::Recoveries
//! [`check_twin`]: crate::check_twin
//! [`check_twins`]: crate::check_twins
//! [`check_process_starts`]: crate::check_process_starts
//! [`check_shell_words`]: crate::check_shell_words
//! [`Twins`]: crate::Twins
//! [ADR-0025]: https://github.com/crumbkit/crumbkit/blob/main/docs/decisions/api/help/checks/0025-help-checks.md
//! [output budget docs]: https://github.com/crumbkit/crumbkit/blob/main/docs/behaviour/output/budget/README.md
//! [command reference docs]: https://github.com/crumbkit/crumbkit/blob/main/docs/behaviour/help/reference.md
//! [checks docs]: https://github.com/crumbkit/crumbkit/blob/main/docs/behaviour/checks/README.md
//! [opt-outs docs]: https://github.com/crumbkit/crumbkit/blob/main/docs/behaviour/adoption/opt-outs.md
//! [schema commands docs]: https://github.com/crumbkit/crumbkit/blob/main/docs/behaviour/schemas/commands.md
//! [golden files docs]: https://github.com/crumbkit/crumbkit/blob/main/docs/behaviour/checks/golden-files.md
#![doc = include_str!("../README.md")]
#![cfg_attr(test, allow(clippy::disallowed_methods, reason = "BASE-5: test code"))]

mod allow;
mod budget;
mod codes;
#[cfg(feature = "contracts")]
mod contracts;
mod documents;
mod effects;
mod examples;
mod exits;
mod failures;
mod filters;
mod goldens;
mod grammar;
mod help;
mod listings;
mod names;
mod opt_outs;
mod output_budget;
mod pages;
mod process_starts;
mod recoveries;
mod reference;
mod released;
mod runs;
mod schemas;
mod screen;
// The shell check runs sh, bash, zsh and fish, which Windows does not have.
#[cfg(unix)]
mod shells;
mod sizes;
#[macro_use]
mod suite;
mod temp;
#[cfg(test)]
mod testing;
mod tree;
mod twins;
mod weights;

pub use crate::allow::{Allow, Rule};
pub use crate::budget::Budget;
#[cfg(feature = "contracts")]
pub use crate::contracts::{
    Exempt, PRODUCER_VARIABLE, Pinned, check_reader_fixture, check_vectors,
};
pub use crate::documents::{check_document_ids, check_mounts};
pub use crate::effects::check_effects;
pub use crate::examples::{Examples, check_examples, example_golden_name};
pub use crate::exits::check_exit_codes;
pub use crate::failures::{FailureReader, ReadFailure, RecoveryStep};
pub use crate::filters::check_filters;
pub use crate::goldens::check_help_goldens;
pub use crate::grammar::check_grammar;
pub use crate::help::check_help;
pub use crate::listings::check_listings;
pub use crate::names::check_names;
pub use crate::opt_outs::check_opt_outs;
pub use crate::output_budget::check_output_budget;
pub use crate::pages::Pages;
pub use crate::process_starts::check_process_starts;
pub use crate::recoveries::{
    Failing, Recoveries, RuntimeFailing, RuntimePlace, Unprovoked, check_recoveries,
};
pub use crate::reference::check_command_reference;
pub use crate::released::check_released_shapes;
pub use crate::schemas::check_schema_goldens;
pub use crate::screen::check_screen;
#[cfg(unix)]
pub use crate::shells::{EVERY_SHELL_VARIABLE, check_shell_words};
pub use crate::sizes::{Budgets, check_help_sizes};
pub use crate::suite::{Check, Suite};
pub use crate::twins::{Twin, Twins, check_twin, check_twins};
pub use crate::weights::{PathBudgets, check_path_weights};
// These items exist for cargo-crumbkit's `weigh`, which sums path totals and
// reads output weights with the code that `check_path_weights` uses. No
// tool calls them, so they stay out of the documentation.
#[doc(hidden)]
pub use crate::weights::{UnreadableGolden, output_weight, path_totals};
