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
`crumbkit_test::check_cli` from an ordinary test, which checks mounts,
document IDs, names, and listing flags in one call:

```rust
#[test]
fn cli_conventions_hold() {
    crumbkit_test::check_cli(&Cli::command(), &TOOL);
}
```

Tools that embed a `SKILL.md` can also call
`crumbkit_test::check_skill(&Cli::command(), include_str!("../skill/SKILL.md"))`
to verify every fenced shell example parses cleanly against the clap tree,
and `crumbkit_test::check_released_shapes` to catch accidental breaking
changes in frozen `v1` JSON schemas.
[shelf's convention tests](../../examples/shelf/tests/conventions.rs) show
them together.

Next: [Where to go next](../tutorial.md#where-to-go-next).
