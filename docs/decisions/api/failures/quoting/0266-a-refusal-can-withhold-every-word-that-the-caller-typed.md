# ADR-0266. A refusal can withhold every word that the caller typed

- Date: 2026-12-13
- Status: accepted

## Context

A refused command line prints clap's message, which quotes the word that
clap refused, such as `unexpected argument '--srot' found` or `invalid value
'doe@example.com' for '--role <ROLE>'`. The failure document repeats the word
under `argument`, `value` or `subcommand`, and the recovery of a `--limit`
above its bound runs every word that the caller typed. A person who types an
email address, a token or a secret reference where a flag or a value belongs
then sees it printed, and so does a log that keeps the output.

One adopting tool asked for a way to print a refusal without those words. It
had worked around crumbkit by rendering the refusal into a discarded sink and
printing a refusal of its own, which had to rebuild the failure document by
hand. The crumbkit tool that found eight medium findings of the same kind
(ADR-0263) shows that other tools meet the same need. `Quoted` does not cover
it: it prints name-shaped text, and half of a split email address, such as
`doe`, is name-shaped.

## Decision

- `Refused::withhold_typed(self) -> Self`, a sibling of `Refused::as_json`,
  fixes a refusal to print none of the words that the caller typed.
- The refusal prints a fixed sentence for clap's kind of error: an unknown
  word, an unknown subcommand, an invalid value, a value that failed
  validation, too many or too few values, a conflict, a missing `=`, missing
  arguments and invalid UTF-8, with one sentence for every other kind.
- A sentence names a flag, an argument or a subcommand only when a command on
  the walked path declares it and does not hide it. A flag or a subcommand
  that clap suggests is still named, and a hidden one is not. An invalid
  value lists the visible possible values of its argument.
- The fields `argument`, `value` and `subcommand` are left out of the failure
  document, and `Refused::culprit` returns `None`.
- The code, the exit code, the usage lines and the recovery stay as they
  are. The one exception is the recovery of a `--limit` above its bound,
  which runs the typed words with `--all`. That refusal offers what other
  refusals offer, the `-h` call of its command, and keeps the field `most`.
- A refusal of a view flag that names the typed value, as an unknown
  `--fields` name does, says only that the flag names a value that the
  command does not take. Its hint, which lists the valid names, stays.
- The accessors that return what the caller typed, such as `Refused::typed`
  and `Refused::error`, still return it, because they print nothing.
- A tool that does not call the method sees no change.

## Consequences

An adopting tool deletes its own refusal printer and prints crumbkit's. The
person who mistyped sees the kind of mistake, the usage line and the `-h`
call, and has to look back at the command line to find the word. Calls that
a tool's refusal functions return stay as the tool built them, so a tool
that withholds typed words keeps them out of those calls itself.

Considered: quoting each typed word through `Quoted`, which prints the
name-shaped half of an email address; a `Guide` option that withholds the
words for every refusal of a tool, which a tool can build from this method
once a second tool needs it; a public builder for the failure document, which
a tool no longer needs once crumbkit prints the withheld refusal itself.
