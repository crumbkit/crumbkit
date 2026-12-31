# Behaviour

These pages state what crumbkit does now: what a tool's callers see and
which conventions crumbkit enforces. Each page links to its items'
rustdoc, which holds their contracts. Each section ends with a "Why:" line
that names the decision records holding its reasons.

- [Parsing](parsing/README.md): `parse`, its stops and refused command
  lines, [aliases](parsing/aliases.md) and
  [shell completion](parsing/completion.md).
- [Output](output/README.md): the result formats, the
  [result shapes](output/shapes/README.md),
  [listings](output/listings/README.md),
  [value types](output/values/README.md), [streams](output/streams.md), the
  [output budget](output/budget/README.md),
  [child processes](output/child-processes.md),
  [terminal detection](output/terminal.md), [cells](output/cells/README.md),
  [text columns](output/text-columns/README.md),
  [styles](output/styles/README.md) and the
  [JSON layout](output/json-layout.md).
- [Failures](failures/README.md): the failure model, codes and recoveries,
  [recoveries and alternatives](failures/recoveries/README.md),
  [deriving `Failure`](failures/derive.md),
  [source excerpts and failure readers](failures/excerpts-and-readers.md) and
  [exit codes](failures/exit-codes.md).
- [Help](help/README.md): help pages, the `help` command and topics,
  [leaf examples and columns](help/examples.md),
  [`commands list`](help/commands-list.md), the
  [command reference](help/reference.md), [help weight](help/weight.md),
  the [skill check](help/skill-check/README.md), the
  [skill draft](help/skill-draft/README.md) and the
  [help checks](help/checks.md).
- [Effects](effects/README.md): effects, dry runs and confirmation,
  [questions](effects/questions.md) and [write guards](effects/write-guards.md).
- [Schemas](schemas/README.md): JSON documents, their ids and schemas, and
  the [schema commands](schemas/commands.md).
- [Adoption](adoption/README.md): the tool record, the core crate, the public
  API, [opt-outs](adoption/opt-outs.md) and
  [declarations](adoption/declarations.md).
- [Run observer](run-observer/README.md): the observers that hear what
  each run did.
- [Usage log](usage-log/README.md): the local usage log,
  [trace context](usage-log/trace-context.md) and the
  [usage report](usage-log/report.md).
- [Checks](checks/README.md): what crumbkit-test enforces on a
  tool, and [code coverage](checks/coverage/README.md) for declared codes.
- [Process runs](process-runs/README.md): the states of a run, including the
  overdue report that leaves the child running.
- [Processes](processes.md): running another program whose output a tool
  reads, with crumbkit-process.
- [Interrupts](interrupts/README.md): stopping a command over many items on
  the first Ctrl-C, with crumbkit's `interrupt` feature.
- [Durable files](durable-files.md): replacing a file atomically and
  locking a lock file, with crumbkit-durable, and
  [its helpers](durable-helpers/README.md).
- [Reading documents](reading/README.md): reading another tool's documents
  and failure document with crumbkit-client.
- [Clock](clock/README.md): reading the clock, with crumbkit-clock.
- [Text types](text-types/README.md): checked text, with crumbkit-value.
- [Queries](queries/README.md): crumbkit-query.
