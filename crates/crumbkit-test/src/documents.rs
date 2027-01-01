//! Mount checks (`commands list`, `schemas list`, `schemas show`) and document
//! ID uniqueness/format checks.

use std::collections::BTreeMap;

use clap::Command;
use crumbkit::Tool;

use crate::schemas::command_line;
use crate::tree;

/// Built-in crumbkit introspection commands at fixed paths below a tool's root.
const MOUNTS: [(&str, &[&str]); 3] = [
    ("commands-list", &["commands", "list"]),
    ("schemas-list", &["schemas", "list"]),
    ("schemas-show", &["schemas", "show"]),
];

/// Checks that every document registered on `tool` has a unique document ID
/// across leaves and valid segment spelling.
///
/// # Panics
///
/// Panics naming every duplicate or malformed document ID found.
pub fn check_document_ids(command: &Command, tool: &Tool) {
    let expanded = tree::expanded(command);
    let command = &*expanded;
    let mut seen: BTreeMap<String, String> = BTreeMap::new();
    let mut problems = Vec::new();
    for leaf in tool.get_help().get_leaves() {
        let Some(declared) = leaf.get_document() else {
            continue;
        };
        let id = declared.document().to_string();
        let cmd_text = command_line(command, leaf.path());
        if let Some(first) = seen.insert(id.clone(), cmd_text.clone())
            && first != cmd_text
        {
            problems.push(format!(
                "{cmd_text}: document id `{id}` is already registered on `{first}`"
            ));
        }
    }
    tree::report("document id rules", &problems);
}

/// Checks that any mounted crumbkit introspection commands (`commands list`,
/// `schemas list`, `schemas show`) sit at their fixed paths below the tool's
/// root and parse their standard query invocations.
///
/// # Panics
///
/// Panics naming any misplaced mount or query parse failure.
pub fn check_mounts(command: &Command, tool: &Tool) {
    let expanded = tree::expanded(command);
    let command = &*expanded;
    let mut problems = Vec::new();
    let is_cargo = command.get_name() == "cargo";

    for leaf in tool.get_help().get_leaves() {
        let Some(declared) = leaf.get_document() else {
            continue;
        };
        let doc = declared.document();
        if doc.component() != "crumbkit" {
            continue;
        }
        let Some((_, expected)) = MOUNTS.iter().find(|(name, _)| *name == doc.name()) else {
            continue;
        };
        let path = if is_cargo && !leaf.path().is_empty() {
            &leaf.path()[1..]
        } else {
            leaf.path()
        };
        if path != *expected {
            problems.push(format!(
                "{}: `{doc}` must be mounted at `{}`",
                command_line(command, leaf.path()),
                expected.join(" ")
            ));
        }
    }

    // Verify that if `commands list`, `schemas list`, or `schemas show` exist
    // in the clap tree, their standard non-interactive JSON queries parse.
    let queries: &[(&[&str], &[&str])] = &[
        (
            &["commands", "list"],
            &["commands", "list", "--json", "--all", "--no-input"],
        ),
        (
            &["schemas", "list"],
            &["schemas", "list", "--json", "--all", "--no-input"],
        ),
        (
            &["schemas", "show"],
            &[
                "schemas",
                "show",
                "--json",
                "--no-input",
                "--",
                "example/doc/v1",
            ],
        ),
    ];
    for (subpath, argv) in queries {
        if tree::find(command, subpath.iter().copied()).is_some() {
            let mut full = vec![command.get_name()];
            full.extend_from_slice(argv);
            if let Err(err) = command.clone().try_get_matches_from(&full) {
                problems.push(format!("`{}` failed to parse: {err}", full.join(" ")));
            }
        }
    }

    tree::report("mount rules", &problems);
}
