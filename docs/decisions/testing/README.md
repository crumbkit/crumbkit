# ADR-0019. Testing

- Date: 2026-10-08
- Status: accepted

## Decision

These records decided how crumbkit proves its behaviour and its
performance: golden files, end-to-end tests, recovery chains, property
tests and fuzzing, and performance budgets.

## Children

- [ADR-0004. Golden files](0004-golden-and-snapshot-tests.md)
- [ADR-0005. End-to-end tests](0005-cli-end-to-end-tests.md)
- [ADR-0177. The twin check trusts only the codes that crumbkit's crates list](0177-twin-check-trusts-listed-codes.md)
- [ADR-0185. One suite runs every convention check](0185-convention-suite.md)
- [ADR-0053. Recovery chains](0053-recovery-chains.md)
- [ADR-0163. Example preconditions](0163-example-preconditions.md)
- [ADR-0239. An unprovoked entry can list a whole area](0239-unprovoked-area.md)
- [ADR-0232. SNAPSHOTS=overwrite is safe with parallel test processes](0232-overwrite-is-safe-with-parallel-test-processes.md)
- [ADR-0006. Property tests and fuzzing](0006-property-tests-and-fuzzing.md)
- [ADR-0008. Performance budgets](0008-performance-budgets-and-benchmarks.md)
- [ADR-0311. crumbkit's report commands need no Page, and a command that reports on what the caller named takes an opt-out](0311-crumbkit-s-report-commands-need-no-page.md)
