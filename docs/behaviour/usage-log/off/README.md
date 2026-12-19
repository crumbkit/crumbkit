# Turning the usage log off

Setting `CRUMBKIT_USAGE_LOG` to any value other than `1`, `on`, `true` or
`yes` (in any case), such as `0` or `off`, turns the log off in every tool
built with crumbkit-usage. The run then installs no recorder, writes no line
and creates no directory or file. An unset or empty variable, or one of those
four values, leaves the log on. No value prints a message. A log written
earlier stays until the user deletes it, and deleting it is safe. A tool that
clears the environment of the crumbkit tools it starts passes
`CRUMBKIT_USAGE_LOG` on.

Why: ADR-0272.
