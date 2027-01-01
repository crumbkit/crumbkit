use std::time::Duration;

use super::parse_duration;

const MINUTE: u64 = 60;
const HOUR: u64 = 60 * MINUTE;
const DAY: u64 = 24 * HOUR;

#[test]
fn a_duration_takes_each_unit_that_the_tools_read() {
    let cases = [
        ("500ms", Duration::from_millis(500)),
        ("30s", Duration::from_secs(30)),
        ("2m", Duration::from_secs(2 * MINUTE)),
        ("1h", Duration::from_secs(HOUR)),
        ("7d", Duration::from_secs(7 * DAY)),
        ("2w", Duration::from_secs(14 * DAY)),
        ("2 hours", Duration::from_secs(2 * HOUR)),
        ("5 m", Duration::from_secs(5 * MINUTE)),
        ("1h 30m", Duration::from_secs(HOUR + 30 * MINUTE)),
        ("1h30m", Duration::from_secs(HOUR + 30 * MINUTE)),
        ("  60s  ", Duration::from_secs(60)),
        ("0", Duration::ZERO),
    ];
    for (text, expected) in cases {
        assert_eq!(parse_duration(text), Ok(expected), "{text}");
    }
}

#[test]
fn a_duration_refuses_text_that_names_no_length_of_time() {
    for text in ["", "5", "-5m", "5m ago", "1mo", "1y", "soon", "5 parsecs"] {
        assert!(parse_duration(text).is_err(), "{text}");
    }
}

#[test]
fn a_refused_duration_gives_one_message_with_examples_and_never_repeats_the_text() {
    let message = parse_duration("soon\u{1b}[2J").unwrap_err();

    assert!(message.contains("1h 30m"), "{message}");
    assert!(!message.contains("soon"), "{message}");
    assert!(!message.contains('\n'), "{message}");
}

#[test]
fn a_duration_longer_than_jiff_counts_is_refused() {
    assert!(parse_duration("1000000000000000s").is_err());
}
