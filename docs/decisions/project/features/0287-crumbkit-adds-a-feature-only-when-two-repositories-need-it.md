# ADR-0287. crumbkit adds a feature only when two repositories need it

- Date: 2026-12-24
- Status: accepted
- Supersedes: ADR-0122

## Context

ADR-0122 let one adopter's request for an ordinary need add a feature, and
it counted a use in `examples/` as a second adopter. A review of
crumbkit's features estimated that 10 to 15 of them have no user, and six
of those sit in modules of about 2,600 lines with their tests. The owner
decided that crumbkit adds a feature only when two repositories will use
it, and that a feature nothing uses is deleted.

## Decision

- A feature is a new `Document` option, `Row` constant, `Tool` setting or
  `Leaf` setting. crumbkit adds one only when two repositories need it.
  Neither repository is crumbkit, so a use in `examples/` does not count.
  The rule is API-1.
- The pull request that adds a feature names both repositories in a new
  entry of `users.toml`, with the text that shows a use and the day it
  merged.
- An option that encodes one tool's particular output stays in that tool as
  glue.
- Every Monday the `users` workflow runs `cargo xtask users`. It clones each
  named repository anonymously and searches its `.rs` files for the
  entry's text. It fails when an entry older than 60 days has fewer than
  two repositories that use the feature and gives no reason. It opens no
  issue.
- A feature that the check finds short is removed in the next breaking
  release, after a check that nothing uses it, or its entry gets a reason.
- `users.toml` starts empty. The rule governs features added from this
  date; the existing features are not recorded.

## Consequences

An adopter keeps glue in its own tool until a second repository needs the
same feature, so adopters wait longer for features. The check reads only
public repositories, so an entry for a feature that a private repository
needs gives a reason in words that do not name it. The search is a plain
text match and can count a repository that mentions the feature only in a
comment, so review checks that each entry's text is specific.

Considered: keeping ADR-0122's three grounds, counting a use in
`examples/`, and finding features automatically.
