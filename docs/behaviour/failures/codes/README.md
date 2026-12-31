# Codes

This page is part of [Failures](../README.md).

## Codes and their spelling

A `Code` is its spelling, one text such as `shelf::books::not_found`, and its
three segments are slices of that text: the owning component, the area and the
reason. `Code::as_str` returns the spelling as the tool declared it, a
`&'static str` for a declared code, which a tool hands to a library that takes
its codes as text. Each
segment is one or more words joined by single hyphens, where each word is
lowercase ASCII letters, digits and underscores, such as `not_found` or
`book-club`. A hyphen never leads, trails or follows another hyphen, so a code
never starts like a flag. A tool declares a code with
`Code::from_spelling("shelf::books::not_found")` in a `const`, which refuses
text that is not three segments joined by `::` as a compile error naming the
broken part, and `Code::runtime` applies the same rule to a code learnt at run
time, such as a plugin's. The area is a noun from the tool's domain, such as `books`, so moving
code does not change a code (OUTPUT-2). Each error type lists its codes in a
`CODES` list, which crumbkit-test's `check_twins` and `check_recoveries` read.

Every code prints in [`Spelling::COLONS`](../../../../crates/crumbkit-codes/src/code.rs),
which joins the segments with `::`. `parse` and `Run::new` carry the spelling in
the `Run`, so `finish`, `stream` and `hand_over` print in it. `Code` has no
`Display`, so every printed code goes through the spelling, which writes the
tool's name in place of `crumbkit` in crumbkit's own codes, while `as_str` of
such a code keeps `crumbkit`. `Code::from_spelling` refuses
characters that let two different codes look the same, because callers match a
code exactly.

crumbkit's own codes are public constants in `crumbkit::codes`, which
`codes::ALL` lists, so a tool's tests can name them. A tool's failures print
these codes with the tool's name as the component, as the next section
describes. crumbkit decides when each failure happens, its message and its
recovery.

Why: ADR-0001, ADR-0086, ADR-0056, ADR-0156, ADR-0186.

## The tool's name

A tool's output names the tool wherever crumbkit's own names would appear.
crumbkit's codes print with the tool's name as their component, so a tool
named `shelf` prints `shelf::cli::usage`. Its documents print the tool's
name in their ids, such as `shelf/failure/v1`, and the output budget
variable is `SHELF_OUTPUT_BUDGET`. The pages of this tree write the name as
`<tool>` and the variable as `<TOOL>_OUTPUT_BUDGET`. Help, notes and the
command reference name neither crumbkit nor its crates.

The name is the clap name of the root command, or the last word of the
tool record's `root` when the tool runs below another program, so
`cargo crumbkit` keeps the name `crumbkit`.
[`Tool::tool_name`](../../../../crates/crumbkit/src/tool.rs) derives it, and
[`ToolName`](../../../../crates/crumbkit/src/tool_name.rs) spells it:

- A document id lowercases the name and has `-` in place of each character
  that a document component does not allow, so `my-tool` prints
  `my-tool/failure/v1`.
- A code component lowercases the name and has `_` in place of each
  character other than a lowercase ASCII letter, a digit and `_`, including
  each `-`, so `my-tool` prints `my_tool::cli::usage`. The component is
  also the start of the tool's environment variables, which cannot hold a
  `-`.
- A variable starts with the code component in capitals, such as
  `MY_TOOL_OUTPUT_BUDGET`. When the component starts with a digit, the
  variable starts with `_`, because a POSIX shell cannot set a variable
  whose name starts with a digit. A tool named `2fa` reads
  `_2FA_OUTPUT_BUDGET`.
- A name without an ASCII letter or digit is spelled `tool` in each place.

Only crumbkit's own codes and documents change. A tool's own codes and the
document of its failure form print as the tool declared them. The Rust
constants, such as `crumbkit::codes::CLI_USAGE`, and the checked-in schema files
keep the `crumbkit` component, and the tool's output spells them with the tool's
name. No check detects a tool's own code that equals one of crumbkit's codes
spelled with the tool's name, such as a declared `shelf::cli::usage`.

Why: ADR-0079.

## Codes learned at run time

A tool that learns a code only at run time, such as from a plugin's answer, gets
it from [`Code::runtime`](../../../../crates/crumbkit-codes/src/code/runtime.rs), which
takes the one spelled text, checks its segments by the same rule and returns a
`Code<'a>` that borrows the text. crumbkit keeps no copy of a run-time code, so a
tool makes any number of them. Text that does not split into three segments
returns `RuntimeCodeError::Parts`, a segment that breaks the rule returns
`RuntimeCodeError::Segment`, and the tool reports the failure under a code of
its own.

A failure that keeps a run-time code stores the `CodeBuf` that `Code::to_buf`
returns, which owns the spelling, and answers `Failure::code` with
`CodeBuf::as_code`. An observer that keeps a tolerated code stores a `CodeBuf`
in the same way.

A `CODES` list cannot name a run-time code, so such a failure supplies its own
recovery. `check_recoveries` does not follow the recovery of a code from a
component that no declared code has, such as a plugin's, and counts such codes
in its report. It reports a code from a declared component that is not declared.
It finds a printed code's component from the text before the area, as [recovery
chains](../../checks/recovery-chains/README.md) describes. A run-time code cannot be
listed by an [exit](../exit-codes.md), so its failure exits with 1 unless its
segments equal those of a listed code.

`Recoveries::new` and `Twins::new` take one list of codes, such as a derived
`CODES`, a literal `&[A, B]`, or `&codes` of a `Vec<Code<'_>>` that a test built
with `Code::runtime` and bound before the call. A tool with several error types
calls `Recoveries::lists` or `Twins::lists` with the `CODES` list of each one.
It lists a code that no test provokes with `Unprovoked::new`, as it lists a
declared constant.

Why: ADR-0001, ADR-0037, ADR-0085, ADR-0088, ADR-0089, ADR-0205, ADR-0217, ADR-0235.
