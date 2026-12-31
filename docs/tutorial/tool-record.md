# 3. A tool record

This is step 3 of [Getting started](../tutorial.md).

In [`step_3/main.rs`](../../examples/tutorial/src/bin/step_3/main.rs), a
`Tool` gives `jars list` a leaf: examples for its help page, its effects,
and the document it prints:

```rust
const TOOL: Tool = Tool::new().help(
    Help::new().leaves(&[Leaf::new(&["jars", "list"])
        .examples(&[
            Example::new(&[], "Print the first page of jars"),
            Example::new(&["--shelf", "top"], "Print the jars on the top shelf"),
        ])
        .effects(Effects::read_only())
        .document(JARS_LIST)]),
);
```

`main` passes the tool record to `parse` in place of `Tool::new()`:

```rust
    let parsed = crumbkit::parse::<Cli>(&TOOL);
```

`pantry jars list -h` now lists the examples and the line
`Effects: read-only, closed-world.`, and `--help` describes each column
with its field's doc comment. The [examples docs] cover examples and
columns, and the [effects docs] cover effects. A tool record also takes goal
headings and help topics ([help docs]).

Next: [4. Convention tests](convention-tests.md).

[examples docs]: ../behaviour/help/examples.md
[effects docs]: ../behaviour/effects/README.md
[help docs]: ../behaviour/help/README.md
