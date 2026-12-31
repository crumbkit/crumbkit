# Input and output

This page is part of [Processes](../processes.md).

The child's standard input is the null device, bytes that a thread writes
and then closes, the tool's own input, or a duplicate of a file or a pipe's
read end that the tool holds. The writer stops early, with no
failure, when the child closes its input.

`Input::Bytes` clears its buffer when it drops, so a secret given to a child
does not stay in the tool's memory. It clears that buffer alone, and the
`Debug` output of the settings prints only its length.

Each output stream has a `Capture`, which one constructor for each kind
returns. The default is `Capture::discard()`.

- `Capture::discard()` sends the stream to the null device.
- `Capture::inherit()` sends the stream to the tool's own. With
  `Scope::Child` and `Input::Inherit`, a child that the person answers stays
  in the tool's foreground group, and the tool carries on when it ends.
- `Capture::whole(limit)` keeps the stream's first `limit` bytes. A longer
  stream is over its limit, and `.over(..)` takes an `OverLimit` that decides
  what happens then: `Stop`, the default, stops the child, and `Sink` reads
  the rest of the stream and drops it, so the child runs to its end.
- `Capture::secret(limit)` keeps a secret, as
  [process runs](../process-runs/README.md#a-secret-capture) describes.
- `Capture::tail(limit)` reads the whole stream and keeps its last `limit`
  bytes.
- `Capture::lines(queue, total)` splits the stream into lines and pushes
  each line, without its end, to a queue from `line_queue` while the child
  runs. A last line with no end is pushed when the stream ends. The first
  time the stream passes `total` bytes, it is over its limit, `.over(..)`
  decides what happens as for `whole`, and no line is pushed after that.
  `.end(..)` sets the byte that ends a line, such as a NUL, and the default
  is a newline. `.line(..)` sets the most bytes of one line, and without it
  only `total` applies. A line that passes it does the same as the stream
  with `LongLine::Over`, the default of `.long(..)`. With `LongLine::Skip` the
  run drops that line up to its end and delivers the next one, and
  `Captured::long_line` says that it dropped one.

`RunOptions::stdout_copy` and `stderr_copy` give a function each chunk of the
stream as the run reads it, whatever the capture keeps, so a tool can show the
output and keep a bounded copy. A function that blocks holds the reader and so
the child and the run. A function that panics gets no more chunks, the child
runs on, and the run ends with `RunError::Run`.

`Captured::over_limit` tells whether the kept bytes, or the lines
delivered, passed a limit, and `Captured::long_line`
tells whether one line passed its limit. `ChildFinished::first_stdout` gives the time from the
start to the first byte of standard output.

The caller takes each line with `Lines::recv` or `Lines::recv_timeout`,
which return `None` once the run has ended and the queue is empty. The run
ends the queue on every return path, including a start failure and a
cancel before the start. A full queue makes the run's reader wait, and the
child then waits on its full pipe. Once the run begins to stop the child,
a full queue drops each line at once. Once the child has exited by itself,
a full queue waits for the caller until half of `DRAIN_GRACE` has passed
since the reap, and then drops each line while the reader goes on reading
the pipe until `DRAIN_GRACE` after the reap. `Lines::lost` gives the last
dropped line after the run ends. It is the stream's last line when the
reader reached the end of the pipe. Three cases leave it as another line.
A process outside the child's group that holds the pipe open and goes on
writing, or a reader too slow to reach the end within the second half of
the grace, leaves it as the last line read when the reads ended, which can
be part of a line. A stream over its limit stops pushing lines while the
reader goes on, so `lost` is the last line dropped before the limit, and
`Captured::over_limit` shows that case. A later queued line clears `lost`,
so `None` does not show that no line was dropped. A caller that
drops its `Lines` lets the run read the rest of the stream and drop it, so
the child runs to its end. Each queue serves one run, so a `RunOptions`
value with a `Lines` capture serves one run too.

On Unix each read waits on its pipe with `poll`, so every thread that the
run starts is joined, even while a descendant outside the group holds a pipe
open. On Windows a reader blocks until its pipe closes, and ending the job
closes every pipe that the job's processes held.

Why: ADR-0171, ADR-0176, ADR-0188.
