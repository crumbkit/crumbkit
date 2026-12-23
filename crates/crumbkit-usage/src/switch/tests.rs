use std::ffi::{OsStr, OsString};

use crumbkit::ToolName;

use super::{is_usage_variable, turned_off, variable};

/// Returns a value that is not valid UTF-8 on this platform.
fn not_utf_8() -> OsString {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt as _;
        OsStr::from_bytes(b"o\xffn").to_owned()
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStringExt as _;
        OsString::from_wide(&[0x6f, 0xd800, 0x6e])
    }
}

#[test]
fn an_unset_empty_or_on_value_in_any_case_leaves_the_log_on() {
    assert!(!turned_off(None));
    for value in [
        "", "1", "on", "true", "yes", "ON", "On", "TRUE", "True", "YES", "yEs",
    ] {
        assert!(!turned_off(Some(OsStr::new(value))), "{value:?}");
    }
}

#[test]
fn any_other_value_including_a_typo_spaces_or_non_utf_8_turns_the_log_off() {
    for value in [
        "0", "off", "OFF", "false", "no", "disabled", "enabled", " on", "on ", " 1", "y", "2",
        "on\n",
    ] {
        assert!(turned_off(Some(OsStr::new(value))), "{value:?}");
    }
    assert!(turned_off(Some(&not_utf_8())));
}

#[test]
fn each_tool_reads_its_own_variable_spelled_as_its_other_variables() {
    assert_eq!(variable(ToolName::new("shelf")), "SHELF_USAGE_LOG");
    assert_eq!(variable(ToolName::new("my-tool")), "MY_TOOL_USAGE_LOG");
    assert_eq!(variable(ToolName::new("2fa")), "_2FA_USAGE_LOG");
    assert_eq!(variable(ToolName::new("--")), "TOOL_USAGE_LOG");
}

#[test]
fn the_const_check_accepts_exactly_the_variable_that_the_tool_reads() {
    for name in [
        "shelf",
        "my-tool",
        "My.Tool",
        "2fa",
        "a_b",
        "--",
        "",
        "caf\u{e9}",
        "cargo crumbkit",
    ] {
        let read = variable(ToolName::new(name));
        assert!(is_usage_variable(name, &read), "{name:?} reads {read}");
    }
}

#[test]
fn the_const_check_refuses_any_other_variable() {
    for (name, wrong) in [
        ("shelf", "CRUMBKIT_USAGE_LOG"),
        ("shelf", "SHELF_USAGE_LO"),
        ("shelf", "SHELF_USAGE_LOGS"),
        ("shelf", "shelf_USAGE_LOG"),
        ("my-tool", "MY-TOOL_USAGE_LOG"),
        ("2fa", "2FA_USAGE_LOG"),
        ("--", "___USAGE_LOG"),
        ("", "_USAGE_LOG"),
    ] {
        assert!(
            !is_usage_variable(name, wrong),
            "{name:?} does not read {wrong}"
        );
    }
}
