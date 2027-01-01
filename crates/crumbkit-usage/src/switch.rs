//! The switch that turns one tool's usage log off (`<TOOL>_USAGE_LOG`).

use std::ffi::OsStr;

use crumbkit::ToolName;

const SUFFIX: &str = "USAGE_LOG";
const ON: [&str; 4] = ["1", "on", "true", "yes"];

pub(super) fn variable(tool: ToolName) -> String {
    tool.variable(SUFFIX)
}

pub(super) fn off(tool: ToolName) -> bool {
    let value = std::env::var_os(variable(tool));
    turned_off(value.as_deref())
}

fn turned_off(value: Option<&OsStr>) -> bool {
    value.is_some_and(|value| {
        !value.is_empty()
            && !value
                .to_str()
                .is_some_and(|text| ON.iter().any(|on| text.eq_ignore_ascii_case(on)))
    })
}
