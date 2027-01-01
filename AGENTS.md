# Working on crumbkit

Run before pushing:

```sh
cargo fmt --check
CARGO_BUILD_WARNINGS=deny cargo clippy --workspace --all-targets --all-features
cargo nextest run --workspace --all-features
cargo test --doc --workspace --all-features
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
cargo deny --locked check bans licenses sources
cargo shear
zizmor .
```

- Keep `crumbkit` small, fast, and ergonomic for CLIs built on clap.
- Prefer direct code over compliance scaffolding or meta-tests.
