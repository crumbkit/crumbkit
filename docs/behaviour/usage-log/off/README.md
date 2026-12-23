# Turning the usage log off

Each tool reads its own variable, named as its other variables are: the
tool's name in capitals, with `_` in place of each character other than a
letter, a digit and `_`, followed by `_USAGE_LOG`, such as
`SHELF_USAGE_LOG` for shelf and `MY_TOOL_USAGE_LOG` for `my-tool`. Setting
it to any value other than `1`, `on`, `true` or `yes` (in any case), such
as `0` or `off`, turns that tool's log off. An unset or empty variable, or
one of those four values, leaves the log on. No value prints a message,
and no variable turns off every tool at once.

`parse` reads the variable once, when it gives the log the tool's name.
With the log off, the run writes no line, creates no directory or file,
reads no `<TOOL>_PROGRAM` variable and gives its children no trace ids or
variables. The observer and the signal thread that `start` installed stay
for the rest of the run, and a signal ends the run without a line.

The help of `self usage` names the log's file and the variable, in notes
that `crumbkit_usage::self_usage_leaf!` writes. A log written earlier stays
until the user deletes it, and deleting it is safe. A tool that clears the
environment of another tool it starts passes that tool's variable on.

Why: ADR-0280.
