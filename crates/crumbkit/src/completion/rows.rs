//! The script that `completion print` prints.

use std::borrow::Cow;
use std::fmt;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::Serialize;
use serde::ser::{SerializeStruct, Serializer};

use super::shell::Shell;

/// Returns the schema of a row's `shell` field.
fn shell_property() -> serde_json::Value {
    serde_json::json!({
        "description": "The shell: bash, elvish, fish, powershell or zsh.",
        "enum": ["bash", "elvish", "fish", "powershell", "zsh"],
    })
}

/// A shell's registration script, as `completion print` prints it. The text
/// output is the script, and the JSON document holds the shell beside it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Script {
    pub(crate) shell: Shell,
    pub(crate) text: String,
}

impl fmt::Display for Script {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

impl Serialize for Script {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut script = serializer.serialize_struct("Script", 2)?;
        script.serialize_field("shell", &self.shell)?;
        script.serialize_field("text", &self.text)?;
        script.end()
    }
}

impl JsonSchema for Script {
    fn schema_name() -> Cow<'static, str> {
        "Script".into()
    }

    fn schema_id() -> Cow<'static, str> {
        "crumbkit::completion::Script".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "description": "A shell's registration script for the tool's completion.",
            "type": "object",
            "properties": {
                "shell": shell_property(),
                "text": {
                    "description": "The registration script, which the shell runs once to register the tool's completion.",
                    "type": "string",
                },
            },
            "required": ["shell", "text"],
        })
    }
}
