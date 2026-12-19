//! The switch that turns the usage log off in every tool built with
//! crumbkit-usage: the `CRUMBKIT_USAGE_LOG` variable (ADR-0272).

use std::ffi::OsStr;

#[cfg(test)]
mod tests;

/// The variable that turns the usage log off.
const VARIABLE: &str = "CRUMBKIT_USAGE_LOG";

/// The values that leave the log on, in any ASCII case.
const ON: [&str; 4] = ["1", "on", "true", "yes"];

/// Returns whether this process's `CRUMBKIT_USAGE_LOG` turns the log off.
/// This module owns that environment read (RUST-4).
pub(super) fn off() -> bool {
    #[expect(
        clippy::disallowed_methods,
        reason = "the usage log owns its environment reads, which give the switch that turns it off"
    )]
    let value = std::env::var_os(VARIABLE);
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
