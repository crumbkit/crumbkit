# Run records

This page is part of [Usage log](../README.md).

## What each part of a run reports

- `parse`, `parse_from` and `parse_to` report the command path and the long
  name of each flag the caller typed, read from clap's value source and
  including global flags, or the short name such as `-q` for a flag without
  a long one.
- They report a request for help as `short` for `-h` and `long` for
  `--help` or the `help` command, with the command path that the help names.
- For a refused command line they report how many flags name no flag of the
  command, clap's suggested real flag, the exit code of a refused command line,
  and the code `<tool>::cli::usage`.
- For a parsed command line they report how many values the command's
  positional arguments with the value name `ID` received. Only an older
  crumbkit wrote `picked`.
- `finish` and `finish_to` report the exit code as the number they return,
  including a tool's code that the tool record declares for the run's first
  failure, the code of a failure or refusal, the bytes written to standard
  output, and whether a listing left out rows of its source, as one that shows
  fewer rows than its total or comes from a capped source does. A batch reports
  the code of its first failure. `out_bytes` counts what standard output's writer accepted, which may differ from what the reader got ([run observer](../../run-observer/README.md)).
- A [stream](../../output/streams.md) reports its run as `finish` does.
- A run that never reaches `finish` or a stream's end, such as a child
  process or the tool's own exit path, reports its exit with
  [`events::ended`](../../../../crates/crumbkit/src/events.rs). The line records
  the tool's real exit number, such as 124, because `ExitCode` cannot be
  read back as a number. `ended` returns that number as the `ExitCode` for
  `main` and writes the line at once, so a tool that then exits through
  `std::process::exit` still has its line.
- A run that reports a failure and carries on past it reports the code with
  [`events::tolerated`](../../../../crates/crumbkit/src/events.rs). The line's
  `tolerated` field lists the first 8 distinct codes in the order reported, and
  drops later codes, so the line stays within its size limit.
- crumbkit-aliases' `Aliases::expand` calls
  [`events::aliased`](../../../../crates/crumbkit/src/events.rs) when it replaces
  an [alias](../../parsing/aliases.md). The line then records `"alias": true`
  and the expanded command. crumbkit-aliases has no feature of its own.
- `ended`, `tolerated` and `aliased` live in `crumbkit::events`, exist in
  every build and do nothing without an installed observer.

crumbkit sends each report to the [run observer](../../run-observer/README.md),
and the log's observer passes it to the recorder. Every report does nothing
when no observer or no recorder is installed. A report is a load of the
observer, a lock of a static `Mutex` and a check of its state, and only `parse` copies the
words of the command line, once.

Why: ADR-0029, ADR-0037, ADR-0041, ADR-0043, ADR-0057.

## The record

The line is the `<tool>/usage/v1` record, whose schema is checked in as
[`usage-v1.json`](../../../../crates/crumbkit-usage/schemas/usage-v1.json). The schema
lists every field and what it holds, and its `schema` field accepts any
tool's `<tool>/usage/v1`, such as `shelf/usage/v1`. A field that does not apply to the run
is left out. `trace`, `run` and `parent` place the run in a W3C trace, as
[trace context](../trace-context.md) describes. The `empty` and `facts` fields
are optional, and a record with them keeps the `v1` id. Every field other
than `facts` is one that crumbkit writes and checks.

Two optional core fields are never left out to fit the line. `lock_ms` sums
the milliseconds spent waiting for locks (`lock_waited`, fed by
`PathLock::waited`) and is left out when 0. `context` is one `Label` set with
`context`; the last call wins.

Why: ADR-0029, ADR-0007, ADR-0095, ADR-0234.

## The tool's own facts

A tool records facts that crumbkit cannot see, such as the requests it sent
to a server and the time it waited for them, under the record's `facts`
field. The tool keeps them in a type of its own that implements
[`Extension`](../../../../crates/crumbkit-usage/src/facts.rs), and changes that
value during the run with `crumbkit_usage::extend`. Without a started log,
`extend` does nothing. When the line is written, each extension writes its
facts through `Facts`, which takes three kinds:

- a count under a `Key`, such as `"counts": {"requests": 3}`;
- a `Label` under a `Key`, such as `"labels": {"route": ["/books/{id}"]}`;
- the wall-clock time that the run spent blocked waiting on another
  system, such as `"waited_ms": 1520`. Overlapping waits count once: a tool
  that sends several requests at once records the time from the first
  request's start to the last one's end, so the figure never passes the
  run's wall time. Several calls to `Facts::waited` add.

A `Key` is 1 to 32 bytes of lowercase letters, digits and `_`, starting
with a letter. A `Label` is 1 to 64 bytes of ASCII letters, digits, braces
and `_-./:`, so it holds a route template, a status class or a kind of
target, and no space, query string or `@`. Both hold a `&'static str` and
are built by a `const fn`, so a tool declares them as constants and a bad
one fails to compile. A run may keep several extensions, such as the
tool's own and one of a library it uses: counts under one key add, labels
under one key are kept once each in the order written, and waiting times
add. A count of 0 is left out, and a section with nothing in it is left
out.

The facts count towards the line's limit of 1 KiB. A line that would pass
it with its facts is written without them. The closure passed to `extend`
runs while the log holds its lock, so a call to `extend` or a crumbkit
report that it makes on the same thread is skipped without a word. The
closure must be short and must not wait on other threads: on SIGINT or
SIGTERM the log waits at most 500 ms for its lock, and then lets the
signal end the process without a line. An extension's `write` runs when
the line is written, which can be on the thread that answers the signal,
and nothing bounds it, so it must be short and must not wait on other
threads too.

A closure or a `write` that panics leaves the line without facts, and the
line is still written. The panic message is printed to standard error.
When panics unwind, the run keeps its exit code and a signal still ends
the process. Under `panic = "abort"`, or with a panic hook that ends the
process, the panic ends the run instead.

shelf's `books show` records how many books it looked up and how many were
missing.

Why: ADR-0144.

## What the record never holds

The record holds no argument values, URLs, ids, paths, error text or messages.
Inside crumbkit, its types enforce this. Every name in the record is built from
a `clap::Command` for its name, its version or a path of its subcommands, from a
`clap::Arg` for its long or short flag name, or from a crumbkit `Code` as the
run printed it, so no crumbkit code can put a word that the caller typed into a
name. The counts are numbers, the trace ids are hex that crumbkit generated or
validated, and the command line appears only as a keyed hash.

The types do not check the text that the tool itself gives its commands,
arguments, version and codes. In the tool's facts, the types keep text to
the keys and labels that the tool declares as `&'static str` constants,
and they cannot stop a tool from writing a value, such as an id, as a
count.

shelf's end-to-end test in
[`tests/usage.rs`](../../../../examples/shelf/tests/usage.rs) plants
`s3cr3t-<field>-PLANTED` in option values, positionals, a command path, an
unknown flag's name and its value, a help topic, an unknown command,
`TRACEPARENT` and `TRACESTATE`, and fails when any line of the log holds
`PLANTED`.

Why: ADR-0029.
