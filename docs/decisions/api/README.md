# ADR-0018. API

- Date: 2026-10-08
- Status: accepted

## Decision

These records decided what an adopter writes and what their tool's
callers see: the error model and failure forms, the public API and its
compatibility promises, the clap-free core crate, JSON documents and the
commands that serve their schemas, how a tool adopts crumbkit and opts out
of its conventions, shell completion, the result formats, help and the
checks of a tool's help pages, command effects and the questions that pick
missing values, personal aliases, the run observer, and the usage log with
its trace context.

## Children

- [ADR-0002. Public API and semver](0002-public-api-and-semver.md)
- [ADR-0027. Aliases](0027-aliases.md)
- [ADR-0057. Run observer](0057-run-observer.md)
- [ADR-0075. Several run observers](0075-several-observers.md)
- [ADR-0079. The tool's name in place of crumbkit's](0079-tool-names.md)
- [ADR-0081. Seams for one adopter removed](0081-seams-for-one-adopter-removed.md)
- [ADR-0085. Public items without a caller removed](public-items/README.md)
- [ADR-0096. Rows decide their problems](0096-rows-decide-their-problems.md)
- [ADR-0162. Compile-fail guards for removed items deleted](0162-removed-item-guards-deleted.md)
- [ADR-0192. Agent skills](0192-agent-skills.md)
- [ADR-0209. observe says whether it installed an observer](0209-observe-says-whether-it-installed-an-observer.md)
- [ADR-0196. Completion](completion/README.md)
- [ADR-0054. Adoption](adoption/README.md)
- [ADR-0055. Failures](failures/README.md)
- [ADR-0022. Help](help/README.md)
- [ADR-0038. Effects](effects/README.md)
- [ADR-0040. Schemas](schemas/README.md)
- [ADR-0028. Usage](usage/README.md)
- [ADR-0031. Output](output/README.md)
- [ADR-0170. Processes](processes/README.md)
- [ADR-0099. The types that need no clap](core/README.md)
- [ADR-0229. Aliases](aliases/README.md)
- [ADR-0240. Interrupts](interrupts/README.md)
- [ADR-0265. Reading](reading/README.md)
- [ADR-0308. File reads](file-reads/README.md)
- [ADR-0294. Clock](clock/README.md)
- [ADR-0297. Values](values/README.md)
- [ADR-0323. Queries](queries/README.md)
