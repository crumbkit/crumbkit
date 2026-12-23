#[test]
fn the_leaf_names_the_tool_s_log_file_and_its_variable_and_never_the_library() {
    let leaf = crate::self_usage_leaf!(&["self", "usage"], "my-tool", "MY_TOOL_USAGE_LOG");

    assert_eq!(leaf.path(), &["self", "usage"]);
    assert_eq!(
        leaf.get_notes(),
        &[
            "The usage log is usage.jsonl in my-tool's folder of the state directory, such as ~/.local/state/my-tool/usage.jsonl",
            "MY_TOOL_USAGE_LOG=off turns my-tool's usage log off, and so does any value other than 1, on, true or yes",
        ]
    );
    for note in leaf.get_notes() {
        assert!(!note.to_lowercase().contains("crumbkit"), "{note}");
    }
    assert!(leaf.get_document().is_some());
    assert!(leaf.get_effects().is_some());
}
