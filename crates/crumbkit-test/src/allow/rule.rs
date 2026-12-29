//! The rules that a tool can opt out of, with the id and the costs of
//! each.

/// A rule of crumbkit's conventions that a tool can opt out of with an
/// [`Allow`](crate::Allow). Each rule names the check that enforces it.
///
/// The rule of [`check_grammar`](crate::check_grammar) that reserves the
/// word `help` has no opt-out, because crumbkit's `parse` answers `help`
/// itself, and an opt-out could not change that.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Rule {
    /// [`check_grammar`](crate::check_grammar): a command without
    /// subcommands sits directly under the tool. Its id is
    /// `grammar/root-leaf`.
    RootLeaf,
    /// [`check_grammar`](crate::check_grammar): a resource's name is not
    /// lowercase words joined by single dashes. Its id is
    /// `grammar/resource-name`.
    ResourceName,
    /// [`check_effects`](crate::check_effects): a visible leaf declares no
    /// effects. Its id is `effects/declared`.
    Effects,
    /// [`check_effects`](crate::check_effects): a command has its own
    /// `--dry-run` in place of crumbkit's `DryRun`. Its id is
    /// `effects/dry-run`.
    DryRun,
    /// [`check_effects`](crate::check_effects): a destructive leaf has no
    /// `--yes`. Its id is `effects/yes`.
    Yes,
    /// [`check_effects`](crate::check_effects): a tool that can ask a
    /// question, because its tool record has a picker or a command has `--yes`,
    /// has no `--no-input` from `crumbkit::NoInput` at its root. Its id is
    /// `effects/no-input`, and its opt-out names the root.
    NoInput,
    /// [`check_effects`](crate::check_effects): a leaf whose effects are
    /// `crumbkit::help::Effects::replacing` has no `--expect` from
    /// `crumbkit::Expect`. Its id is `effects/expect`.
    Expect,
    /// [`check_effects`](crate::check_effects): a command has its own
    /// `--expect` in place of crumbkit's `Expect`. Its id is
    /// `effects/expect-flag`.
    ExpectFlag,
    /// [`check_effects`](crate::check_effects): a leaf that writes takes
    /// many items in a positional argument and declares neither
    /// `all_or_none` nor `per_item` on its effects. Its id is
    /// `effects/items`.
    Items,
    /// [`check_names`](crate::check_names): help shows a second name for a
    /// command or an argument. Its id is `names/one-name`.
    OneName,
    /// [`check_names`](crate::check_names): the tool record names aliases on
    /// the root's help, with `Help::aliases`, that differ between machines.
    /// Its id is
    /// `names/personal-aliases`, and its opt-out names the root.
    PersonalAliases,
    /// [`check_listings`](crate::check_listings): a `list` command lacks
    /// `--limit` or `--all`. Its id is `listings/list-pages`.
    ListPages,
    /// [`check_listings`](crate::check_listings): a `show` command does not
    /// take from 1 to 100 ids. Its id is `listings/show-ids`.
    ShowIds,
    /// [`check_filters`](crate::check_filters): an option that accepts many
    /// values does not accept both repeats and commas. Its id is
    /// `filters/repeats-and-commas`.
    RepeatsAndCommas,
    /// [`check_filters`](crate::check_filters): one use of an option takes
    /// several values. Its id is `filters/one-value-per-use`.
    OneValuePerUse,
    /// [`check_examples`](crate::check_examples): the check skips the
    /// examples of a command, or one example that
    /// [`Allow::example`](crate::Allow::example) names. Its id is `examples/run`.
    Examples,
    /// [`check_help`](crate::check_help): a visible command without
    /// subcommands has no leaf with an example. Its id is `help/examples`,
    /// and its opt-out covers the command it names and every command below
    /// it.
    HelpExamples,
    /// [`check_help`](crate::check_help): a leaf whose effects change
    /// something and whose command takes a view flag declares no document
    /// with `Leaf::document` or `Leaf::stream`, and does not declare that it
    /// prints no result with `Leaf::prints_no_result`. Its id is
    /// `help/document`, and its opt-out covers the command it names and
    /// every command below it. The other rules of `check_help` take no
    /// opt-out.
    HelpDocument,
    /// [`check_document_ids`](crate::check_document_ids): a command prints
    /// its document without crumbkit's envelope, because its document has
    /// `Envelope::Without`. Its id is `documents/envelope`.
    Envelope,
    /// [`check_document_ids`](crate::check_document_ids): a command prints
    /// every field of each row in JSON without `--full`, because its row
    /// type sets `Row::WHOLE`. Its id is `documents/rows-whole`.
    RowsWhole,
    /// [`check_exit_codes`](crate::check_exit_codes): the tool record declares
    /// a single exit code from 126 to 128 or from 160 to 255, which a shell
    /// also reports for its own reasons. Its id is `exit-codes/shell-code`.
    ShellExitCode,
    /// [`check_exit_codes`](crate::check_exit_codes): the tool record declares
    /// the exit code 1 or 2, which already mean crumbkit's default failure
    /// and a refused command line. Its id is `exit-codes/shared-exit`.
    SharedExit,
    /// [`check_recoveries`](crate::check_recoveries): the check runs no
    /// command line below a command and follows no recovery into it. Its id
    /// is `recoveries/follow`.
    Recoveries,
    /// [`check_recoveries`](crate::check_recoveries): a recovery of a
    /// command fails with the code of the failure it follows or of an
    /// earlier failure of its chain. Its id is `recoveries/same-code`, and
    /// its opt-out names the command that the recovery runs, which marks a
    /// step that a person or an agent must complete by hand first.
    SameCode,
    /// [`check_recoveries`](crate::check_recoveries): a recovery of a
    /// command holds a placeholder that a field of the command's failure
    /// fills, so an agent must copy the value itself. Its id is
    /// `recoveries/field-value`, and its opt-out names the command whose
    /// failure printed the recovery.
    FieldValue,
    /// [`check_recoveries`](crate::check_recoveries): a failure with one of
    /// the tool's declared codes offers no `run`, `terminal`, `retry` or
    /// `hint` step,
    /// such as a failure whose recovery is `Recovery::None`. Its id is
    /// `recoveries/next-step`, and its opt-out names the command that
    /// failed. The opt-out declares the exception that ADR-0001 allows, so
    /// the reason shows in the report of
    /// [`check_opt_outs`](crate::check_opt_outs).
    NextStep,
    /// [`check_recoveries`](crate::check_recoveries): a failure with one of
    /// the tool's declared codes writes one of the tool's own commands as
    /// text in a hint, the repair of an `after` step or the reason of a
    /// `none` step, where a typed step would let an agent run it. Its id is
    /// `recoveries/prose-command`, and its opt-out names the command whose
    /// failure printed the text.
    ProseCommand,
    /// [`check_recoveries`](crate::check_recoveries): the message of a
    /// failure with one of the tool's declared codes holds a value that the
    /// caller gave on the command line, or a path, that none of its fields
    /// carries, or the check cannot read the message. Its id is
    /// `recoveries/message-value`, and its opt-out names the command that
    /// failed.
    MessageValue,
    /// [`check_twins`](crate::check_twins): a declared code that a command
    /// line provokes has no twin, because no single word of the line causes
    /// it. Its id is `twins/no-twin`, and its opt-out, made with
    /// [`Allow::untwinned`](crate::Allow::untwinned), names the refused command line.
    NoTwin,
    /// [`check_screen`](crate::check_screen): a command prints more than
    /// one screen by default, prints a list of rows, or prints a listing
    /// without crumbkit's `Page` or without the count line. A command takes
    /// the opt-out when something else bounds its rows: it prints a document
    /// that the caller names, it is a full-screen view, or it reports on what
    /// the caller named. Its id is `screen/one-screen`.
    OneScreen,
}

/// What skipping [`Rule::OneScreen`] costs an agent, which
/// [`Rule::costs`] returns.
const ONE_SCREEN_COSTS: &[&str] = &[
    "A person at an 80 by 24 terminal must scroll back to read the start of the output.",
    "An agent reads every row into its context, and a list cut short without its count line makes a missing row look absent.",
];

impl Rule {
    /// Returns the rule's id, the check's name and the rule's name joined by
    /// `/`, such as `grammar/root-leaf`, which [`check_opt_outs`] prints.
    ///
    /// [`check_opt_outs`]: crate::check_opt_outs
    pub(crate) const fn id(self) -> &'static str {
        match self {
            Self::RootLeaf => "grammar/root-leaf",
            Self::ResourceName => "grammar/resource-name",
            Self::Effects => "effects/declared",
            Self::DryRun => "effects/dry-run",
            Self::Yes => "effects/yes",
            Self::NoInput => "effects/no-input",
            Self::Expect => "effects/expect",
            Self::ExpectFlag => "effects/expect-flag",
            Self::Items => "effects/items",
            Self::OneName => "names/one-name",
            Self::PersonalAliases => "names/personal-aliases",
            Self::ListPages => "listings/list-pages",
            Self::ShowIds => "listings/show-ids",
            Self::RepeatsAndCommas => "filters/repeats-and-commas",
            Self::OneValuePerUse => "filters/one-value-per-use",
            Self::Examples => "examples/run",
            Self::HelpExamples => "help/examples",
            Self::HelpDocument => "help/document",
            Self::Envelope => "documents/envelope",
            Self::RowsWhole => "documents/rows-whole",
            Self::ShellExitCode => "exit-codes/shell-code",
            Self::SharedExit => "exit-codes/shared-exit",
            Self::Recoveries => "recoveries/follow",
            Self::SameCode => "recoveries/same-code",
            Self::FieldValue => "recoveries/field-value",
            Self::NextStep => "recoveries/next-step",
            Self::ProseCommand => "recoveries/prose-command",
            Self::MessageValue => "recoveries/message-value",
            Self::NoTwin => "twins/no-twin",
            Self::OneScreen => "screen/one-screen",
        }
    }

    /// Returns what skipping the rule costs an agent, one sentence each,
    /// which [`check_opt_outs`](crate::check_opt_outs) prints.
    pub(crate) const fn costs(self) -> &'static [&'static str] {
        match self {
            Self::RootLeaf => &[
                "Each such leaf adds a line to the root help, which an agent reads first.",
                "The leaf's name can collide with a resource that the tool adds later.",
                "An agent cannot guess the leaf's siblings from the noun and verb pattern.",
            ],
            Self::ResourceName => &[
                "An agent that spells resources as lowercase dashed words cannot reach this resource by that spelling.",
            ],
            Self::Effects => &[
                "An undeclared leaf reads as unknown, and an agent must assume the worst.",
                "Help prints no `Effects:` line, and `commands list` writes `null` under `effects`.",
            ],
            Self::DryRun => &[
                "The flag means what the tool makes it mean, which can differ from what `--dry-run` means in other tools.",
                "The run's JSON document has no `dry_run` field, so an agent cannot tell a dry run from a real one.",
            ],
            Self::Yes => &[
                "An agent without a terminal cannot run the command, or the command runs without asking anyone.",
            ],
            Self::NoInput => &[
                "A script or an agent cannot tell the tool that nobody can answer, so the tool relies on detecting it.",
                "The flag is missing from this tool while other tools take it, so a caller that passes it gets a refusal.",
            ],
            Self::Expect => &[
                "Two concurrent writers can lose each other's changes, because the command replaces data without checking that it is the version the caller read.",
            ],
            Self::ExpectFlag => &[
                "The flag means what the tool makes it mean, which can differ from what `--expect` means in other tools.",
                "A failed check does not fail with the tool's `version::conflict` code, so an agent cannot tell a conflict from another failure by its code.",
            ],
            Self::Items => &[
                "An agent that retries after a failure cannot tell which items the first run changed.",
            ],
            Self::OneName => &[
                "Each visible second name costs help bytes on every read of the page.",
                "An agent learns two spellings and can copy either one.",
            ],
            Self::PersonalAliases => &[
                "Root help differs between machines, because each person's aliases file adds its own names.",
                "An agent can copy an alias from help that does not exist on another machine or in a script that another person runs.",
                "Help golden files and help budgets measure help with the shipped aliases only, so a long aliases file can push the root help past its budget unchecked.",
            ],
            Self::ListPages => &[
                "An agent cannot bound the rows that the command prints, so one run can fill its context.",
                "An agent that passes `--limit` or `--all`, as other listings take them, gets a refusal.",
            ],
            Self::ShowIds => &["An agent runs the command once for each id."],
            Self::RepeatsAndCommas => &[
                "An agent that writes the form the option does not accept gets a refusal or a wrong value.",
            ],
            Self::OneValuePerUse => &[
                "One use of the option reads the words after it as more values, so a positional argument after it becomes a value.",
            ],
            Self::Examples => &[
                "The examples are not run, so help can show an example that fails.",
                "The command's output weight counts 0 bytes, so its path weight is too low.",
            ],
            Self::HelpExamples => &[
                "The command's help shows no example, so an agent builds its first command line from the argument list alone.",
                "check_examples runs nothing for the command, so its output weight counts 0 bytes and its path weight is too low.",
            ],
            Self::HelpDocument => &[
                "Help offers every view flag on the command, and crumbkit cannot refuse a flag that the output cannot use before the change happens, so the tool's own output decides what the flag does.",
                "An agent that gets a refusal or an output it did not ask for after the change may run the command again and repeat the change.",
            ],
            Self::Envelope => &[
                "An agent cannot predict the document's shape from the conventions and must read its schema with `schemas show`.",
                "The document has no `schema` id, `truncated` or `failures`, so a program cannot tell which document it read, whether it holds every row, or which ids failed.",
            ],
            Self::RowsWhole => &[
                "--json prints every field of each row, so the document costs more tokens than the compact columns.",
            ],
            Self::ShellExitCode => &[
                "An agent cannot tell the code from the one a shell reports, such as 126 when the shell cannot run the tool or 127 when it cannot find it.",
            ],
            Self::SharedExit => &[
                "The exit code has two meanings, so an agent must read the failure's code to learn which one applies.",
            ],
            Self::Recoveries => &[
                "No test shows that the command's recoveries lead anywhere, so a recovery can lead back to the same failure or name a command that no longer runs.",
            ],
            Self::SameCode => &[
                "An agent that follows the recovery sees a code that its chain already had and must read the output to learn that the step worked.",
            ],
            Self::FieldValue => &[
                "An agent that follows the recovery must copy the value from the failure's field into the placeholder itself, where a recovery built with `Call::value` would carry the value.",
            ],
            Self::NextStep => &[
                "An agent that reads the failure has no command, retry or advice to act on, so it must stop or guess.",
            ],
            Self::ProseCommand => &[
                "An agent must read the command out of the advice to run it, and no test shows that the command still runs.",
            ],
            Self::MessageValue => &["An agent must take the value out of the failure's message."],
            Self::NoTwin => &[
                "No test shows which word of the command line causes the failure, so a test of the refusal can pass while the command fails for another reason.",
            ],
            Self::OneScreen => ONE_SCREEN_COSTS,
        }
    }
}
