//! Tests for cargo-crumbkit as a whole, which hold it to the conventions it
//! measures in other tools.

use clap::CommandFactory as _;
use crumbkit_test::{Budget, Budgets, Examples, Pages, PathBudgets, Recoveries, Twins, Unprovoked};

use crate::cli::{ALLOW, Cli, TOOL};
use crate::error::{DocsError, SkillError, ToolError, WeighError};

/// The budgets of cargo-crumbkit's `-h` pages, which are crumbkit's
/// defaults except the root's, `tool-skill check`'s and `tool-skill draft`'s.
const BUDGETS: Budgets = Budgets::new().nodes(&[
    Budget::new(
        "crumbkit",
        850,
        "The root lists six commands under four goals, including the commands and schemas groups that every crumbkit tool mounts.",
    ),
    Budget::new(
        "crumbkit tool-skill check",
        1_550,
        "The page lists five options of its own, which pick the tools to read and the dispatcher rules for installed skills, about 1,490 bytes.",
    ),
    Budget::new(
        "crumbkit tool-skill draft",
        1_350,
        "The page shows two examples with fixture paths, and the effects and writes lines of a command that builds a tool and replaces a file, about 1,290 bytes.",
    ),
]);

/// The budgets of the paths through cargo-crumbkit's help, which are
/// crumbkit's default except the path of `skills print`.
const PATH_BUDGETS: PathBudgets<'_> = PathBudgets::new("tests/golden/examples").nodes(&[Budget::new(
    "crumbkit skills print",
    32_000,
    "skills print prints the whole embedded skill, and the path reads about 31,600 bytes, which an agent reads once to learn cargo crumbkit, so 32,000 bytes leaves room for small changes to the skill.",
)]);

/// The codes of cargo-crumbkit's failures, one list for each error type.
const CODES: &[&[crumbkit::Code<'static>]] = &[
    ToolError::CODES,
    WeighError::CODES,
    DocsError::CODES,
    SkillError::CODES,
];

/// The binary that the recovery and twin checks would run. They run no
/// command line, because every code is unprovoked below, so the name is
/// never started.
// The checks need a built binary to start a chain or a twin, and cargo sets
// its path only for integration tests, so these unit tests list every code
// as unprovoked rather than run cargo-crumbkit.
const BINARY: &str = "cargo-crumbkit";

/// The areas of cargo-crumbkit's codes, none of which a unit test can
/// provoke.
const UNPROVOKED: &[Unprovoked<'_>] = &[
    Unprovoked::area(
        "crumbkit",
        "tool",
        "Each code needs cargo crumbkit to build or run the tool that --bin or --installed names, and these unit tests have no built cargo-crumbkit to run.",
    ),
    Unprovoked::area(
        "crumbkit",
        "weight",
        "Each code needs a built tool whose help, golden files or usage log fail weigh, and these unit tests have no built cargo-crumbkit to run.",
    ),
    Unprovoked::area(
        "crumbkit",
        "docs",
        "Each code needs a built tool whose reference cannot be rendered or written, and these unit tests have no built cargo-crumbkit to run.",
    ),
    Unprovoked::area(
        "crumbkit",
        "skill",
        "Each code needs a built tool and a skill file that cannot be read, closed or written, a tool whose crumbkit release the lists section does not describe or cannot be found, or two installed tools that read the same command lines, and these unit tests have no built cargo-crumbkit to run.",
    ),
    Unprovoked::area(
        "crumbkit",
        "usage",
        "The code needs a built tool and a usage directory that cannot be read, and these unit tests have no built cargo-crumbkit to run.",
    ),
];

/// The area of each of cargo-crumbkit's codes, with the noun of
/// cargo-crumbkit's domain that it names. KIT-3 asks that each area be a
/// domain noun, never a module name or a verb, and a person judges that in
/// the review of the pull request that adds the area here.
/// `tool` and `docs` are also the names of modules, which are named after
/// the same nouns.
const AREAS: &[(&str, &str)] = &[
    ("tool", "the binary that cargo crumbkit builds and runs"),
    ("weight", "the size of a tool's help that weigh measures"),
    ("docs", "the reference files that `docs` writes"),
    ("skill", "a tool's skill file"),
    ("usage", "the usage log of a tool's runs"),
];

#[test]
fn every_code_area_is_a_reviewed_noun_of_cargo_crumbkit_s_domain() {
    let used: std::collections::BTreeSet<&str> = CODES
        .iter()
        .flat_map(|codes| codes.iter())
        .map(crumbkit::Code::area)
        .collect();
    let reviewed: std::collections::BTreeSet<&str> = AREAS.iter().map(|(area, _)| *area).collect();

    let unreviewed: Vec<&str> = used.difference(&reviewed).copied().collect();
    let unused: Vec<&str> = reviewed.difference(&used).copied().collect();
    assert!(
        unreviewed.is_empty() && unused.is_empty(),
        "every code's area has one entry in AREAS in src/tests.rs, with the domain noun it names, \
         so its pull request's review judges it (KIT-3). Add an entry for each area without one: \
         {unreviewed:?}. Remove each entry that no code uses: {unused:?}."
    );
}

#[test]
fn every_command_and_argument_has_one_name() {
    crumbkit_test::check_names(&Cli::command(), Pages::rendered(&TOOL), ALLOW);
}

#[test]
fn every_command_is_a_resource_followed_by_list_or_one_of_cargo_crumbkit_s_verbs() {
    crumbkit_test::check_grammar(
        &Cli::command(),
        Pages::rendered(&TOOL),
        &["weigh", "docs", "check", "draft", "install", "print"],
        ALLOW,
    );
}

#[test]
fn every_command_declares_its_effects() {
    crumbkit_test::check_effects(&Cli::command(), &TOOL, ALLOW);
}

#[test]
fn every_list_command_pages() {
    crumbkit_test::check_listings(&Cli::command(), ALLOW);
}

#[test]
fn every_option_with_many_values_accepts_repeats_and_commas() {
    crumbkit_test::check_filters(&Cli::command(), ALLOW);
}

#[test]
fn every_command_leaf_and_topic_meets_the_help_rules() {
    crumbkit_test::check_help(&Cli::command(), &TOOL, ALLOW);
}

#[test]
fn every_exit_code_meets_the_exit_code_rules() {
    crumbkit_test::check_exit_codes(&Cli::command(), &TOOL, ALLOW);
}

#[test]
fn every_help_page_fits_its_size_budget() {
    crumbkit_test::check_help_sizes(&Cli::command(), Pages::rendered(&TOOL), &BUDGETS);
}

#[test]
fn every_path_through_the_help_fits_its_weight_budget() {
    crumbkit_test::check_path_weights(&Cli::command(), Pages::rendered(&TOOL), &PATH_BUDGETS);
}

#[test]
fn every_help_page_matches_its_golden_file() {
    crumbkit_test::check_help_goldens(&Cli::command(), Pages::rendered(&TOOL), "tests/golden/help");
}

#[test]
fn every_document_is_named_after_the_path_of_the_command_that_prints_it() {
    crumbkit_test::check_document_ids(&Cli::command(), &TOOL, ALLOW);
}

#[test]
fn every_released_document_keeps_its_shape() {
    crumbkit_test::check_released_shapes(
        &Cli::command(),
        &TOOL,
        "tests/released",
        "tests/released-breaks.json",
    );
}

#[test]
fn every_crumbkit_command_sits_at_its_fixed_path() {
    crumbkit_test::check_mounts(&Cli::command(), &TOOL);
}

#[test]
fn every_recovery_leads_to_a_command_that_runs() {
    let examples = Examples::new(BINARY, "tests/golden/examples").allow(ALLOW);
    let recoveries = Recoveries::lists(examples, CODES).unprovoked(UNPROVOKED);
    crumbkit_test::check_recoveries(&Cli::command(), &TOOL, &recoveries, "tests/golden");
}

#[test]
fn every_declared_code_has_a_twin_that_the_tool_accepts() {
    let examples = Examples::new(BINARY, "tests/golden/examples").allow(ALLOW);
    let twins = Twins::lists(examples, CODES).unprovoked(UNPROVOKED);
    crumbkit_test::check_twins(&Cli::command(), &TOOL, &twins);
}

#[test]
fn every_child_process_has_a_limit_or_says_why_it_has_none() {
    crumbkit_test::check_process_starts(env!("CARGO_MANIFEST_DIR"));
}

#[test]
fn every_opt_out_matches_the_opt_out_report() {
    crumbkit_test::check_opt_outs(
        &Cli::command(),
        &TOOL,
        ALLOW,
        &BUDGETS,
        Some(&PATH_BUDGETS),
        "tests/golden",
    );
}
