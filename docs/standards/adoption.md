# Adopting crumbkit's standard

crumbkit publishes the rules that come with each of its crates as a
standard, in the shape that
[crumbkit/rust-standards](https://github.com/crumbkit/rust-standards)
uses: one profile per crate under [`profiles/`](../../profiles), whose
tables give each rule's ID, concern group, text and check, and clippy
fragments under [`baseline/clippy/`](../../baseline/clippy). A repository
adopts the standard with an adoption map, as rust-standards'
[adoption.md](https://github.com/crumbkit/rust-standards/blob/main/adoption.md)
describes. This page states only where crumbkit's map differs.

| Profile | Adopt it when the workspace depends on |
| --- | --- |
| [`crumbkit`](../../profiles/crumbkit.md) | `crumbkit` |
| [`crumbkit-durable`](../../profiles/crumbkit-durable.md) | `crumbkit-durable` |
| [`crumbkit-process`](../../profiles/crumbkit-process.md) | `crumbkit-process` |
| [`crumbkit-skills`](../../profiles/crumbkit-skills.md) | `crumbkit-skills` |

The other crates have no profile, because none has a rule to state yet.

## The map

The map is `crumbkit-standards.toml` at the repository's root.

| Table | Holds |
| --- | --- |
| `schema` | `"crumbkit/adoption/v1"` |
| `standards` | `version`, the crumbkit version that the workspace's `Cargo.lock` holds, and `commit`, the commit of that version's release tag |
| `profiles` | the crate names of the profiles above whose crates a package of the workspace depends on (KIT-7) |
| `[[binding]]`, `[[decision]]`, `[[exception]]` | the same fields and meanings as rust-standards' map |

Every crumbkit crate shares one workspace version, so a release tag such
as `v0.6.5` holds the profiles of that release. Taking a new crumbkit
release and taking its rules happen in one change: the change moves the
crates in `Cargo.lock`, `standards.version` and `standards.commit`
together, and takes or excepts each rule that
`git diff <old> <new> -- profiles baseline` shows.

## Reporting it with trew

[trew](https://github.com/crumbkit/trew) reports the map's bound rules
when `standards.toml` adopts it with the index that trew's
`scripts/write-index` writes from the release tag:

```toml
[[adopt]]
file = "crumbkit-standards.toml"
index = "standards/crumbkit.toml"
```

```sh
scripts/write-index standards=<crumbkit/standards commit> \
  crumbkit=<release tag commit> source=crumbkit/crumbkit \
  >standards/crumbkit.toml
```

The `profiles` job of `ci.yml` runs crumbkit/standards' `bin/rule-groups`
over the profiles, so every rule has the concern group that the index
needs.
