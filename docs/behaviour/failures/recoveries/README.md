# Recoveries and alternatives

Every failure states a [`Recovery`](../../../../crates/crumbkit/src/failure.rs).
A `Recovery::Run` call that the tool's command tree cannot render prints as
`None` with crumbkit's reason, so crumbkit never advertises a command the tool
hid. A `Recovery::Run` call can carry concrete values with `Call::value`, so a
failure can suggest the exact command that repairs it. Rendering refuses a
value that the tool would refuse before it runs: a value for a flag, a value
outside the argument's possible values, and a positional value that clap would
read as a flag.

`Recovery::Terminal` names a command that a person must run in a terminal,
such as one that opens an editor or asks questions. Text prints it as
``run `shelf login` in a terminal``, and JSON holds
`{"kind":"terminal","call":"shelf login"}`, so a program that reads the
failure can hand the step to a person and not run it itself. A call that the
tool's command tree cannot render behaves as a `Recovery::Run` call that
cannot render. The call must be concrete, because a terminal runs exactly the
call that prints, so a call with a placeholder from `Call::arg` or `Call::all`
behaves as a call that cannot render. `Call::value` gives an argument a
concrete value, and `Call::flag` adds a flag that takes no value as set, such
as `--password-auth`, so a terminal call can hold both. A flag added with
`Call::arg` is a placeholder.

`Recovery::None` with a reason is the exception for a failure that no step
can repair. A tool declares each such failure with one of its declared codes
through an opt-out from `check_recoveries`'s `Rule::NextStep`
([recovery chains](../../checks/recovery-chains/README.md)).

A failure may offer alternative repairs through `Failure::alternatives`, such
as setting a token variable beside logging in. An alternative that offers no
step is left out. When the recovery offers no step, the first alternative
that offers one takes its place, so the output never says that there is no
next step and then names one. In text, each alternative prints on its own
`help:` line after the recovery's.

A command line of the tool prints in text only when it holds no character that
a table cell escapes, so the line that a person reads is the command that runs.
In text, a recovery or an alternative with another command line counts as one
that offers no step: the first alternative that prints takes its place, and
without one the `help:` line says that the suggested command is not available.
JSON keeps the call. A command line, of the tool or of another program, that
holds a backtick counts the same way. A call from `Call::all` that a field's values fill counts
the same way when a value is an object or a list inside the list.

`Recovery::program` names a command of another program, such as
``Recovery::program(GIT, ["status"])`` with `const GIT: Program =
Program::new("git");`. Text prints it as ``run `git status` ``, with each
argument quoted as `Step::run` quotes it, and JSON holds
`{"kind":"program","program":"git","args":["status"],"run":"git status"}`, so
a program that reads the failure can tell a command of another tool from
advice. `run` is the quoted line, so a reader does not quote it again. An
argument with a control character, a format character or a line or paragraph
separator, U+2028 or U+2029, makes the recovery print as `None`
with the reason that the suggested command is not available, and a debug
build warns. crumbkit does not check that the program exists or accepts the
arguments, and `check_recoveries` reports the step without running it
([recovery chains](../../checks/recovery-chains/README.md)).

`Recovery::Retry` promises that the next run starts clean: the command removes
or reuses what a failed run left, such as a partial file or a stale lock. When
the caller must repair something first, the tool offers `Recovery::after` with
`Then::Retry`. crumbkit does not check that a tool keeps the promise.

`Recovery::after` puts a repair before the step that follows it. The repair is
advice, and `then` is one of `Then::Run(call)`, `Then::Terminal(call)` and
`Then::Retry`, so a repair before a hint, a none or another repair does not
compile. ``Recovery::after("move the file away", Then::Retry)`` prints
``help:  move the file away, then run the same command again``, and with
``Then::Run(Call::new(&["books", "list"]))`` it prints ``help:  move the file
away, then run `shelf books list` ``. JSON holds
`{"kind":"after","repair":"move the file away","then":{"kind":"retry"}}`, and
`then` holds the `run`, `terminal` or `retry` step as it appears alone. A call
in `then` that does not render makes the whole recovery print as `None` with
crumbkit's reason, and a debug build warns. A `Then::Terminal` call with a
placeholder prints the same way. A derived failure writes it as
``recovery = Recovery::after(format!(..), Then::Retry)``. `check_recoveries`
follows the step after the repair ([recovery chains](../../checks/recovery-chains/README.md)).
With a `retry`, the check writes `after a repair, retry` and ends the branch.
With a call, it runs the call as it runs a `run` step and writes `after a
repair, run <call>`. The parser refusing the call is a problem. The call
failing with the code of the failure that offered the step is no problem,
because the check cannot make the repair, so the report writes `fails with
<code>, as before the repair` and the branch ends. Any other code continues the
chain.

Why: ADR-0001, ADR-0252, ADR-0253, ADR-0268, ADR-0271.
