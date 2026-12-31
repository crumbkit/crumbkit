# API standards

These rules are part of [crumbkit's standards](README.md), which say
how each rule gives its reason.

- **API-1.** crumbkit adds a feature only when two repositories need it
  (ADR-0287). A feature is a new `Document` option, `Row` constant, `Tool`
  setting or `Leaf` setting. Neither repository is crumbkit, so a use in
  `examples/` does not count. The pull request that adds a feature names both
  repositories in a new entry of `users.toml`. An option that encodes one
  tool's particular output stays in that tool as glue. Gate: review of the
  pull request, and `cargo xtask users` in the weekly `users` job of
  `users.yml`, which fails when an entry older than 60 days has fewer than two
  repositories that use the feature and gives no reason.
