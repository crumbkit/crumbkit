# ADR-0038. Effects

- Date: 2026-10-12
- Status: accepted

## Decision

These records decided how a command tells a caller what it changes: the
effects that each leaf declares, dry runs, the confirmation that a
destructive command asks for, the questions that pick a missing
argument's values, with how crumbkit decides that a person can answer,
and the guards of a write that replaces data or writes many items.

## Children

- [ADR-0039. Effects, dry runs and confirmation](0039-effects-dry-runs-and-confirmation.md)
- [ADR-0043. Pickers and interactive input](0043-pickers-and-interactive-input.md)
- [ADR-0047. Write guards](0047-write-guards.md)
- [ADR-0221. The durable crate](0221-the-durable-crate.md)
- [ADR-0222. A path lock checks that its file is still at the path](0222-a-path-lock-checks-its-file-is-still-at-the-path.md)
- [ADR-0231. A path lock reports how long its acquire took](0231-a-path-lock-reports-how-long-its-acquire-took.md)
- [ADR-0267. A tool asks crumbkit which coding agent runs it](0267-a-tool-asks-crumbkit-which-coding-agent-runs-it.md)
- [ADR-0285. A durable write keeps the old file's bits or makes the file executable](0285-a-durable-write-keeps-the-old-files-bits-or-makes-the-file-executable.md)
- [ADR-0286. A durable write takes its bytes from a fill step](0286-a-durable-write-takes-its-bytes-from-a-fill-step.md)
- [ADR-0291. A durable create links a synced file to a new name](0291-a-durable-create-links-a-synced-file-to-a-new-name.md)
- [ADR-0299. A tool finds the file a link leads to for a write](0299-a-tool-finds-the-file-a-link-leads-to-for-a-write.md)
- [ADR-0306. Private directories](private-directories/README.md)
