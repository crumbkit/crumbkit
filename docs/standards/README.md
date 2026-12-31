# Standards

Each rule states what crumbkit's own code does and the gate that enforces it:
a lint, an xtask check, or review where no tool reaches. A rule that cites a
decision record leaves its reason to that record in `docs/decisions/`, and a
rule that cites none states its reason itself.

These rules govern crumbkit's own repository. [Adoption](adoption.md)
covers the rules for a program that uses a crumbkit crate.

## Rules

Each page holds the rules of one area.

| Area | Rules |
| --- | --- |
| [Rust](rust.md) | RUST-1 to RUST-11 |
| [API](api.md) | API-1 |
| [Tests](tests.md) | TEST-1 |
| [Output](output.md) | OUTPUT-1 to OUTPUT-3 |
| [Documentation](documentation.md) | DOCS-1 to DOCS-8 |
| [CI](ci.md) | CI-1 to CI-4 |
| [Performance](performance.md) | PERF-1 and PERF-2 |
