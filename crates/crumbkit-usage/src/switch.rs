//! The switch that turns one tool's usage log off: the tool's own
//! `<TOOL>_USAGE_LOG` variable, such as `SHELF_USAGE_LOG` (ADR-0280).

use std::ffi::OsStr;

use crumbkit::ToolName;

#[cfg(test)]
mod tests;

/// The end of the variable's name, after the tool's variable prefix.
const SUFFIX: &str = "USAGE_LOG";

/// The values that leave the log on, in any ASCII case.
const ON: [&str; 4] = ["1", "on", "true", "yes"];

/// Returns the name of the variable that turns the log of `tool` off, such
/// as `SHELF_USAGE_LOG`, spelled as the tool's other variables are
/// (ADR-0079).
pub(super) fn variable(tool: ToolName) -> String {
    tool.variable(SUFFIX)
}

/// Returns whether this process's `<TOOL>_USAGE_LOG` variable turns the log
/// of `tool` off. This module owns that environment read (RUST-4).
pub(super) fn off(tool: ToolName) -> bool {
    #[expect(
        clippy::disallowed_methods,
        reason = "the usage log owns its environment reads, which give the switch that turns it off"
    )]
    let value = std::env::var_os(variable(tool));
    turned_off(value.as_deref())
}

/// Returns whether `value`, the variable as the environment holds it, turns
/// the log off. An unset or empty variable, or one of [`ON`] in any ASCII
/// case, leaves the log on. Any other value turns it off, including a value
/// with spaces around it and one that is not UTF-8, because a wrong off
/// costs only local data.
fn turned_off(value: Option<&OsStr>) -> bool {
    value.is_some_and(|value| {
        !value.is_empty()
            && !value
                .to_str()
                .is_some_and(|text| ON.iter().any(|on| text.eq_ignore_ascii_case(on)))
    })
}

/// Reports whether `variable` is the variable that turns off the log of the
/// tool named `name`, as [`variable`] spells it. [`self_usage_leaf!`]
/// checks the variable that a tool names with it when the tool compiles.
///
/// [`self_usage_leaf!`]: crate::self_usage_leaf
#[doc(hidden)]
#[must_use]
pub const fn is_usage_variable(name: &str, variable: &str) -> bool {
    let name = name.as_bytes();
    let variable = variable.as_bytes();
    // `ToolName` spells a name without an ASCII letter or digit as `tool`,
    // and puts `_` before a prefix that starts with a digit.
    let mut alphanumeric = false;
    let mut index = 0;
    while index < name.len() {
        alphanumeric |= name[index].is_ascii_alphanumeric();
        index += 1;
    }
    let (prefix, digit_first): (&[u8], bool) = if alphanumeric {
        (name, name[0].is_ascii_digit())
    } else {
        (b"TOOL", false)
    };
    let lead = if digit_first { 1 } else { 0 };
    let suffix = SUFFIX.as_bytes();
    if variable.len() != lead + prefix.len() + 1 + suffix.len() {
        return false;
    }
    if digit_first && variable[0] != b'_' {
        return false;
    }
    // A `const fn` cannot call iterator methods, so these loops walk the
    // bytes by index.
    let mut index = 0;
    while index < prefix.len() {
        let byte = prefix[index].to_ascii_uppercase();
        let spelled = if byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_' {
            byte
        } else {
            b'_'
        };
        if variable[lead + index] != spelled {
            return false;
        }
        index += 1;
    }
    let mut at = lead + prefix.len();
    if variable[at] != b'_' {
        return false;
    }
    at += 1;
    let mut index = 0;
    while index < suffix.len() {
        if variable[at + index] != suffix[index] {
            return false;
        }
        index += 1;
    }
    true
}
