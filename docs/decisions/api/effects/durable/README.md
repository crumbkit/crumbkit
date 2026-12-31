# ADR-0321. Durable files

- Date: 2026-12-31
- Status: accepted

## Decision

These records decided how crumbkit-durable replaces, creates and locks a
file so that a crash or a power loss leaves the old file or the new one,
how it finds the file that a link leads to, and how it makes a directory
that only its owner can use. They moved here from the effects records when
that directory neared its word limit.

## Children

- [ADR-0221. The durable crate](0221-the-durable-crate.md)
- [ADR-0222. A path lock checks that its file is still at the path](0222-a-path-lock-checks-its-file-is-still-at-the-path.md)
- [ADR-0231. A path lock reports how long its acquire took](0231-a-path-lock-reports-how-long-its-acquire-took.md)
- [ADR-0285. A durable write keeps the old file's bits or makes the file executable](0285-a-durable-write-keeps-the-old-files-bits-or-makes-the-file-executable.md)
- [ADR-0286. A durable write takes its bytes from a fill step](0286-a-durable-write-takes-its-bytes-from-a-fill-step.md)
- [ADR-0291. A durable create links a synced file to a new name](0291-a-durable-create-links-a-synced-file-to-a-new-name.md)
- [ADR-0299. A tool finds the file a link leads to for a write](0299-a-tool-finds-the-file-a-link-leads-to-for-a-write.md)
- [ADR-0306. Private directories](private-directories/README.md)
