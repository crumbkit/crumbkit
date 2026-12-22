//! cargo-crumbkit's command-line grammar.

use std::path::PathBuf;

use clap::{ArgGroup, Args, Parser, Subcommand};
use crumbkit::commands::{COMMANDS_LIST, CommandsList};
use crumbkit::help::{Effects, Example, Goal, Group, Help, Leaf};
use crumbkit::schemas::{SCHEMAS_LIST, SCHEMAS_SHOW, SchemasList, SchemasShow};
use crumbkit::{NoInput, Tool, ViewFlags};
use crumbkit_skills::Skill;
use crumbkit_test::{Allow, Rule};

use crate::docs::DOCS;
use crate::tool_skill::{ShortForm, SkipGroup, TOOL_SKILL_CHECK, TOOL_SKILL_DRAFT};
use crate::weigh::WEIGH;

#[cfg(test)]
mod tests;

/// Cargo subcommands for tools built with crumbkit.
// cargo runs the binary `cargo-crumbkit` with the words `crumbkit weigh`, so
// the root is named `cargo` and `crumbkit` is its one subcommand. Help and
// every printed command line then start with `cargo crumbkit`, which is what
// a person types.
#[derive(Debug, Parser)]
#[command(name = "cargo", bin_name = "cargo")]
pub struct Cli {
    /// The cargo subcommand, which is always `crumbkit`.
    #[command(subcommand)]
    pub(crate) cargo: CargoCommand,

    /// The flags that choose how the result prints.
    #[command(flatten)]
    pub(crate) view: ViewFlags,

    /// The flag that tells cargo crumbkit that nobody can answer a question.
    #[command(flatten)]
    pub(crate) no_input: NoInput,
}

/// The effects of `weigh` and `tool-skill check`, which build the binary that
/// `--bin` names in the current workspace and run it. The build adds to
/// cargo's target directory, and a second run builds and reads the same.
const BUILDS_AND_RUNS: Effects = Effects::additive().idempotent().runs_program();

/// The effects of `docs` and `tool-skill draft`, which build and run the
/// binary that `--bin` names, as [`BUILDS_AND_RUNS`] does, and replace the
/// file they write with what they render from it. A second run renders the
/// same file.
const BUILDS_AND_REPLACES: Effects = Effects::replacing().idempotent().runs_program();

/// cargo-crumbkit's goal headings and leaves. It gives goal headings to the
/// `crumbkit` group, so `cargo crumbkit -h` lists `weigh` under `Measure a
/// tool's help`, `docs` under `Write a tool's reference`, `tool-skill` and
/// `skills` under `Work with agent skills`, and `commands` and `schemas`
/// under `Explore the commands`. The help of each leaf lists its examples,
/// and its `--help` describes the columns of the rows it prints. Its root is
/// `crumbkit`, because cargo always passes that word, so `cargo crumbkit help`
/// prints the long help of `cargo crumbkit`, and `cargo crumbkit help
/// exit-codes` prints a topic.
pub const TOOL: Tool = Tool::new().help(
    Help::new()
        .root(&["crumbkit"])
        .groups(&[Group::new(
            &["crumbkit"],
            &[
                Goal::new("Measure a tool's help", &["weigh"]),
                Goal::new("Write a tool's reference", &["docs"]),
                Goal::new("Work with agent skills", &["tool-skill", "skills"]),
                Goal::new("Explore the commands", &["commands", "schemas"]),
            ],
        )])
        .leaves(&[
            Leaf::new(&["crumbkit", "weigh"])
                .examples(&[
                    Example::new(&["--bin", "shelf"], "Weigh each path through shelf's help"),
                    Example::new(&["--bin", "shelf", "--json"], "Print the weights as JSON"),
                    Example::new(
                        &["--bin", "shelf", "--usage"],
                        "Add the figures of shelf's own usage log",
                    ),
                ])
                .effects(BUILDS_AND_RUNS)
                .document(WEIGH),
            Leaf::new(&["crumbkit", "docs"])
                .examples(&[Example::new(
                    &["--bin", "shelf"],
                    "Write shelf's reference to its docs/commands.md",
                )])
                .effects(BUILDS_AND_REPLACES)
                .document(DOCS),
            Leaf::new(&["crumbkit", "tool-skill", "check"])
                .examples(&[Example::new(
                    &["--bin", "shelf", "--skill", "tests/fixtures/shelf-skill.md"],
                    "Check every shelf command line in a skill file",
                )])
                .effects(BUILDS_AND_RUNS)
                .document(TOOL_SKILL_CHECK),
            Leaf::new(&["crumbkit", "tool-skill", "draft"])
                .examples(&[
                    Example::new(
                        &[
                            "--bin",
                            "shelf",
                            "--skill",
                            "tests/fixtures/shelf-skill-drafted.md",
                            "--usage",
                            "tests/fixtures/shelf-usage-export",
                            "--check",
                        ],
                        "Check that a skill file holds the sections that a draft from usage writes",
                    ),
                    Example::new(
                        &[
                            "--bin",
                            "shelf",
                            "--skill",
                            "tests/fixtures/shelf-skill-drafted.md",
                            "--check",
                            "--json",
                        ],
                        "Check the sections without usage, which keeps the usage section",
                    ),
                ])
                .effects(BUILDS_AND_REPLACES)
                .document(TOOL_SKILL_DRAFT),
            SkillsCommand::install_leaf(&["crumbkit", "skills", "install"]),
            SkillsCommand::check_leaf(&["crumbkit", "skills", "check"]),
            SkillsCommand::print_leaf(&["crumbkit", "skills", "print"]),
            Leaf::new(&["crumbkit", "commands", "list"])
                .examples(&[Example::new(&[], "List every command")])
                .effects(Effects::read_only())
                .document(COMMANDS_LIST),
            Leaf::new(&["crumbkit", "schemas", "list"])
                .examples(&[Example::new(
                    &[],
                    "List every document that cargo crumbkit prints",
                )])
                .effects(Effects::read_only())
                .document(SCHEMAS_LIST),
            Leaf::new(&["crumbkit", "schemas", "show"])
                .examples(&[Example::new(
                    &["crumbkit/weigh/v1"],
                    "Print the JSON Schema of the document that weigh prints",
                )])
                .effects(Effects::read_only())
                .document(SCHEMAS_SHOW),
        ]),
);

/// cargo-crumbkit's opt-outs from crumbkit's conventions, which its tests
/// pass to every check that takes them.
pub const ALLOW: &[Allow] = &[
    Allow::new(
        Rule::Examples,
        "crumbkit docs",
        "Each run of the example writes shelf's reference into the workspace, so tests/docs.rs runs docs with a file in a temporary directory instead.",
    ),
    Allow::new(
        Rule::Examples,
        "crumbkit skills install",
        "The example test passes HOME on for cargo's builds, so each run of the example would install into the person's own skills directories.",
    ),
    Allow::new(
        Rule::Examples,
        "crumbkit skills check",
        "The example test passes HOME on for cargo's builds, so the output would depend on the person's own skills directories.",
    ),
    Allow::new(
        Rule::Yes,
        "crumbkit docs",
        "docs refreshes the reference that it renders from the tool's commands, as a person or CI asks it to, so a question before each write would stop every refresh and confirm nothing a rerun cannot restore.",
    ),
    Allow::new(
        Rule::Expect,
        "crumbkit docs",
        "docs renders the whole reference from the tool's commands, so two writers write the same text and the file has no version for --expect to compare.",
    ),
    Allow::new(
        Rule::Yes,
        "crumbkit tool-skill draft",
        "draft rewrites only the sections between the crumbkit:generated markers and keeps the rest of the file, and --check writes nothing, so there is nothing for --yes to confirm.",
    ),
    Allow::new(
        Rule::Expect,
        "crumbkit tool-skill draft",
        "draft renders each generated section from the tool's commands and usage and keeps the text outside the markers, so a person's edits survive and the file has no version for --expect to compare.",
    ),
];

/// The cargo subcommands that cargo-crumbkit serves.
#[derive(Debug, Subcommand)]
pub(crate) enum CargoCommand {
    /// Measure and explore tools built with crumbkit.
    #[command(version)]
    Crumbkit {
        /// What to do.
        #[command(subcommand)]
        command: CrumbkitCommand,
    },
}

/// The commands of `cargo crumbkit`.
#[derive(Debug, Subcommand)]
pub(crate) enum CrumbkitCommand {
    /// Measure the bytes that an agent reads on each path through a tool's help.
    Weigh(WeighArgs),
    /// Write a Markdown reference of every command of a tool to a file.
    Docs(DocsArgs),
    /// Draft and check a tool's agent skill.
    ToolSkill {
        /// What to do with the tool's skill.
        #[command(subcommand)]
        command: ToolSkillCommand,
    },
    /// Install cargo crumbkit's own skill.
    Skills {
        /// What to do with cargo crumbkit's skill.
        #[command(subcommand)]
        command: crumbkit::Lazy<SkillsCommand>,
    },
    /// Explore cargo crumbkit's commands.
    Commands {
        /// What to do with the commands.
        #[command(subcommand)]
        command: crumbkit::Lazy<CommandsCommand>,
    },
    /// Explore cargo crumbkit's JSON documents.
    Schemas {
        /// What to do with the documents.
        #[command(subcommand)]
        command: crumbkit::Lazy<SchemasCommand>,
    },
}

crumbkit_skills::skills_command!(
    /// The commands of `cargo crumbkit skills`.
    pub(crate) SkillsCommand,
    "cargo crumbkit"
);

/// The commands for cargo crumbkit's own commands.
#[derive(Debug, Subcommand)]
pub(crate) enum CommandsCommand {
    /// List a branch of cargo crumbkit's commands with their arguments, examples and columns.
    List(CommandsList),
}

/// The commands for the JSON documents that cargo crumbkit prints.
#[derive(Debug, Subcommand)]
pub(crate) enum SchemasCommand {
    /// List the JSON documents that cargo crumbkit prints, with a description of each.
    List(SchemasList),
    /// Print the JSON Schema of each document.
    Show(SchemasShow),
}

/// cargo crumbkit's own agent skill, which `cargo crumbkit skills install`
/// writes into the agent skills directories. It tells an agent what each
/// `cargo crumbkit` command is for, how to audit a tool for places that
/// should use crumbkit, and how to suggest guides from a tool's usage log.
/// Beside it are the table of crumbkit's affordances, the schema of the
/// audit's report, the table of guides for each usage finding and the
/// schema of the guide report.
pub(crate) const SKILL: Skill = Skill::new(
    "cargo-crumbkit",
    env!("CARGO_PKG_VERSION"),
    include_str!("../skill/SKILL.md"),
)
.files(&[
    ("AFFORDANCES.md", include_str!("../skill/AFFORDANCES.md")),
    (
        "audit-report-v1.json",
        include_str!("../skill/audit-report-v1.json"),
    ),
    ("GUIDES.md", include_str!("../skill/GUIDES.md")),
    (
        "guide-report-v1.json",
        include_str!("../skill/guide-report-v1.json"),
    ),
]);

/// The commands for a tool's agent skill.
#[derive(Debug, Subcommand)]
pub(crate) enum ToolSkillCommand {
    /// Check that every command line in a tool's skill names its real commands and flags.
    Check(ToolSkillCheckArgs),
    /// Write the generated sections of a tool's SKILL.md from its commands and exported usage.
    Draft(ToolSkillDraftArgs),
}

/// The arguments of `cargo crumbkit weigh`.
// `--since` requires the group of `--usage` and `--log`, so it needs one of
// them, and `--log` alone turns the figures on.
#[derive(Debug, Args)]
#[command(group(ArgGroup::new("figures").args(["usage", "log"]).multiple(true)))]
pub(crate) struct WeighArgs {
    /// Build this binary of the current workspace and weigh its help
    #[arg(long, value_name = "NAME")]
    pub(crate) bin: String,

    /// Read the examples' golden files from this directory [default: tests/golden/examples in the binary's package]
    #[arg(long, value_name = "DIR")]
    pub(crate) goldens: Option<PathBuf>,

    /// Add the runs, help pages and output of each command from the tool's usage log
    #[arg(long)]
    usage: bool,

    /// Read the usage figures from this log instead of the tool's own; implies --usage
    #[arg(long, value_name = "FILE")]
    pub(crate) log: Option<PathBuf>,

    /// How far back to read the usage log, such as 12h, 7d or 2w [default: 7d]
    #[arg(long, value_name = "DURATION", requires = "figures")]
    pub(crate) since: Option<String>,
}

impl WeighArgs {
    /// Reports whether `weigh` adds the usage figures, which `--usage` or
    /// `--log` asks for.
    pub(crate) const fn usage(&self) -> bool {
        self.usage || self.log.is_some()
    }
}

/// The arguments of `cargo crumbkit docs`.
#[derive(Debug, Args)]
pub(crate) struct DocsArgs {
    /// Build this binary of the current workspace and describe its commands
    #[arg(long, value_name = "NAME")]
    pub(crate) bin: String,

    /// Write the reference to this file [default: docs/commands.md in the binary's package]
    #[arg(long, value_name = "FILE")]
    pub(crate) out: Option<PathBuf>,
}

/// The arguments of `cargo crumbkit tool-skill check`.
// The group needs `--bin` or `--installed`, and `--installed` conflicts
// with `--bin` and needs `--skill`, because an installed tool has no
// package to hold a default skill folder.
#[derive(Debug, Args)]
#[command(group(ArgGroup::new("tools").args(["bin", "installed"]).required(true)))]
pub(crate) struct ToolSkillCheckArgs {
    /// Build this binary of the current workspace and check its skill against its commands
    #[arg(long, value_name = "NAME")]
    pub(crate) bin: Option<String>,

    /// Read the commands of this installed tool on PATH instead of building one
    #[arg(
        long,
        value_name = "NAME",
        value_delimiter = ',',
        conflicts_with = "bin",
        requires = "skill"
    )]
    pub(crate) installed: Vec<String>,

    /// Check this Markdown file or folder [default: skill in the binary's package]
    #[arg(long, value_name = "PATH")]
    pub(crate) skill: Option<PathBuf>,

    /// Read `<root> <group> <name>` as `<DISPATCHER> <group>.<name>`, such as `board call`
    #[arg(long, value_name = "DISPATCHER", value_delimiter = ',', value_parser = ShortForm::parse)]
    pub(crate) short_form: Vec<ShortForm>,

    /// Skip and count the lines of this dispatcher's group, such as `board call lint`
    #[arg(long, value_name = "GROUP", value_delimiter = ',', value_parser = SkipGroup::parse)]
    pub(crate) skip_group: Vec<SkipGroup>,
}

/// The arguments of `cargo crumbkit tool-skill draft`.
#[derive(Debug, Args)]
pub(crate) struct ToolSkillDraftArgs {
    /// Build this binary of the current workspace and draft its skill from its commands
    #[arg(long, value_name = "NAME")]
    pub(crate) bin: String,

    /// Draft this Markdown file [default: skill/SKILL.md in the binary's package]
    #[arg(long, value_name = "FILE")]
    pub(crate) skill: Option<PathBuf>,

    /// Rank the most-used commands from the exported usage files (*.jsonl) under this directory
    #[arg(long, value_name = "DIR")]
    pub(crate) usage: Option<PathBuf>,

    /// List at most this many of the most-used commands
    #[arg(long, value_name = "N", default_value_t = 10)]
    pub(crate) top: usize,

    /// Write nothing, and exit with 1 when a draft would change a section
    #[arg(long)]
    pub(crate) check: bool,
}
