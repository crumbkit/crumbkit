//! Tests for the `value_optional` field of an argument in `commands list`.

use clap::{Arg, ArgAction, Command};
use serde_json::{Value, json};

use super::{CommandRow, Tool};

/// Returns the `value_optional` of each argument of `command`, in order,
/// with `null` for an argument whose row leaves the field out.
fn optional(mut command: Command) -> Value {
    command.build();
    let row = serde_json::to_value(CommandRow::new(
        "board",
        &["approved"],
        &command,
        None,
        &Tool::new(),
        false,
    ))
    .unwrap();
    row["arguments"]
        .as_array()
        .unwrap()
        .iter()
        .map(|argument| {
            argument
                .get("value_optional")
                .cloned()
                .unwrap_or(Value::Null)
        })
        .collect()
}

#[test]
fn an_argument_whose_value_may_be_left_out_reports_true_and_the_others_leave_the_field_out() {
    let command = Command::new("approved")
        .arg(
            Arg::new("stalled")
                .long("stalled")
                .value_parser(["true", "false"])
                .num_args(0..=1)
                .default_missing_value("true"),
        )
        .arg(Arg::new("limit").long("limit").value_name("N"))
        .arg(Arg::new("all").long("all").action(ArgAction::SetTrue))
        .arg(Arg::new("name"));

    assert_eq!(optional(command), json!([true, null, null, null]));
}

#[test]
fn an_argument_that_takes_any_number_of_values_from_none_reports_true() {
    let command = Command::new("approved").arg(Arg::new("tags").long("tags").num_args(0..));

    assert_eq!(optional(command), json!([true]));
}
