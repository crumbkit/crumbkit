use std::ffi::{OsStr, OsString};

use super::turned_off;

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
