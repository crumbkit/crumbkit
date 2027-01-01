//! The name of the program that started a run (`<TOOL>_PROGRAM`).

use schemars::JsonSchema;
use serde::Serialize;

const LONGEST: usize = 32;

pub(super) const RULE: &str = "a program name is 1 to 32 lowercase letters, digits, `-` and `_`, starting with a letter, such as test-runner";

pub(super) const PATTERN: &str = "^[a-z][a-z0-9_-]{0,31}$";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(transparent)]
#[schemars(extend("pattern" = PATTERN))]
pub(super) struct Program(String);

impl Program {
    pub(super) fn new(text: &str) -> Option<Self> {
        is_program(text).then(|| Self(text.to_owned()))
    }
}

pub(super) fn is_program(text: &str) -> bool {
    text.len() <= LONGEST
        && text.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
        && text
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"-_".contains(&byte))
}
