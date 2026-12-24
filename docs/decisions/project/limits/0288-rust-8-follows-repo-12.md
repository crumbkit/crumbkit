# ADR-0288. RUST-8 follows REPO-12

- Date: 2026-12-24
- Status: accepted
- Supersedes: ADR-0203

## Context

ADR-0203 limited each `.rs` file to 600 code lines and did not count
comments or blank lines, so a file could reach about 1,000 lines. The
owner decided that every repository fails a pull request that grows a
source file past 400 lines. crumbkit/standards states that rule as REPO-12
of repo-standards and judges it with `bin/file-size`. On this date 54 of
crumbkit's source files were over 400 lines.

## Decision

- RUST-8 follows REPO-12, which `repo-standards.toml` adopts. A pull
  request adds no source file over 400 lines, takes no source file from
  400 lines or fewer to more than 400, and makes no source file already
  over 400 lines longer.
- Every line counts, comments and blank lines included. Test files are left
  out as `bin/file-size` lists them.
- The `file-size` job of `ci.yml` runs crumbkit/standards' `bin/file-size`
  on every pull request, at the commit that `standards/repo-standards.toml`
  names, and the `gate` job needs it.
- `cargo xtask check` no longer counts code lines.

## Consequences

A file over 400 lines may keep its length or shrink, so a small fix in one
of the 54 files fails until the pull request removes as many lines as it
adds. Comments now count, so a documented module reaches the limit sooner;
the author splits the module and keeps its comments. A rename that git
does not detect counts as a new file. The check compares the whole pull
request with its merge base, so the author moves the file in a pull
request of its own and changes it in the next one.

Considered: keeping the count of code lines, and a limit of 600 lines.
