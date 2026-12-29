use super::Status;

#[test]
fn the_shell_code_of_an_exit_code_is_that_code() {
    assert_eq!(Status::Code(0).shell_code(), 0);
    assert_eq!(Status::Code(7).shell_code(), 7);
}

#[test]
fn the_shell_code_of_a_signal_is_128_plus_its_number() {
    assert_eq!(Status::Signal(2).shell_code(), 130);
    assert_eq!(Status::Signal(9).shell_code(), 137);
}

#[test]
fn the_exit_status_of_a_code_has_that_code() {
    assert!(Status::Code(0).exit_status().success());
    assert_eq!(Status::Code(3).exit_status().code(), Some(3));
}

#[cfg(unix)]
#[test]
fn the_exit_status_of_a_code_keeps_its_low_eight_bits_as_a_wait_status_does() {
    assert_eq!(Status::Code(256 + 3).exit_status().code(), Some(3));
}

#[cfg(unix)]
#[test]
fn the_exit_status_of_a_signal_has_that_signal_and_no_code() {
    use std::os::unix::process::ExitStatusExt as _;

    let killed = Status::Signal(9).exit_status();

    assert_eq!(killed.signal(), Some(9));
    assert_eq!(killed.code(), None);
}

#[cfg(windows)]
#[test]
fn the_exit_status_of_a_signal_on_windows_is_code_1() {
    assert_eq!(Status::Signal(9).exit_status().code(), Some(1));
}
