# 4. Convention tests

This is step 4 of [Getting started](../tutorial.md).

The step 3 file,
[`step_3/main.rs`](../../examples/tutorial/src/bin/step_3/main.rs), declares
a test module:

```rust
#[cfg(test)]
mod tests;
```

[`step_3/tests.rs`](../../examples/tutorial/src/bin/step_3/tests.rs) calls
crumbkit-test's checks from ordinary tests. Each check walks the command
tree and fails with every problem it finds. `Pages::rendered(&TOOL)` gives
the names and grammar checks pantry's tool record:

```rust
#[test]
fn every_command_and_argument_has_one_name() {
    crumbkit_test::check_names(&Cli::command(), Pages::rendered(&TOOL), ALLOW);
}

#[test]
fn every_command_is_a_resource_followed_by_a_verb() {
    crumbkit_test::check_grammar(&Cli::command(), Pages::rendered(&TOOL), &[], ALLOW);
}
```

The file also runs `check_effects`, `check_listings` and `check_help`. With no
opt-outs, `check_names` fails, because help shows the visible alias `ls` as a
second name for `jars list`. pantry could make the alias hidden, which passes
the check and keeps `ls` working. pantry keeps it visible, and opts out of the
rule for that command with a reason:

```rust
const ALLOW: &[Allow] = &[Allow::new(
    Rule::OneName,
    "jars list",
    "Help has shown `ls` since the first release, and people type it.",
)];
```

Every check that takes opt-outs reads the same list. A check fails on an
opt-out that names no command or excuses no problem, so an opt-out goes
away when its command does. `check_opt_outs` writes each opt-out with its
reason and its cost to an agent into a golden file. The [opt-outs docs]
describe opt-outs, and [ADR-0025] records why the checks exist.

pantry has no command directly under its root. A command without subcommands
there, such as `pantry restock`, fails `check_grammar`, because every command
has the form `pantry <resource> <verb>`. A tool that keeps such commands at its
root on purpose declares them once, with one reason, on its tool record:
`Tool::new().help(Help::new().root_verbs(&["restock"], "..."))`. `check_grammar`
then passes them, and root help lists them under a `Verbs` heading. A tool that
wants its root help unchanged declares them in its opt-outs with
`Allow::root_verbs` instead ([root verbs docs]).

pantry calls each check by hand here, so that each one is visible. A tool that
runs the whole set declares one `Suite` constant with the inputs of the checks
and calls `crumbkit_test::conventions!(SUITE)`, which writes one test for each
check. A check that crumbkit-test adds later then reaches the tool with no edit.
A check whose input the suite does not set fails and names the input, so the
tool sets it or skips the check with `.skip(Check::CommandReference, "the reason")`.
[shelf's convention tests](../../examples/shelf/tests/conventions.rs) show a whole
suite, and the [checks docs] describe its inputs.

Next: [Where to go next](../tutorial.md#where-to-go-next).

[ADR-0025]: ../decisions/api/help/checks/0025-help-checks.md
[opt-outs docs]: ../behaviour/adoption/opt-outs.md
[checks docs]: ../behaviour/checks/README.md
[root verbs docs]: ../behaviour/adoption/declarations.md#root-verbs
