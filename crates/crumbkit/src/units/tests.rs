use std::time::Duration;

use super::{Size, parse_duration};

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
fn a_size_takes_binary_short_and_decimal_units() {
    let cases = [
        ("700B", 700),
        ("2KiB", 2048),
        ("512 MiB", 512 << 20),
        ("50GiB", 50 << 30),
        ("1TiB", 1 << 40),
        ("1K", 1024),
        ("3M", 3 << 20),
        ("2G", 2 << 30),
        ("1T", 1 << 40),
        ("4KB", 4_000),
        ("10MB", 10_000_000),
        ("3GB", 3_000_000_000),
        ("1TB", 1_000_000_000_000),
        (" 5G ", 5 << 30),
    ];
    for (text, bytes) in cases {
        assert_eq!(text.parse::<Size>(), Ok(Size(bytes)), "{text}");
    }
}

#[test]
fn a_size_with_a_decimal_rounds_down_to_whole_bytes() {
    assert_eq!("1.5GiB".parse::<Size>(), Ok(Size(1_610_612_736)));
    assert_eq!("0.5K".parse::<Size>(), Ok(Size(512)));
    assert_eq!("1.0001K".parse::<Size>(), Ok(Size(1024)));
    assert_eq!("2.5MB".parse::<Size>(), Ok(Size(2_500_000)));
}

#[test]
fn a_size_refuses_text_that_names_no_size() {
    for text in [
        "", "50", "GiB", "50gigs", "50GB2", "-1GiB", ".5G", "5.G", "1.2.3G", "1e3K",
    ] {
        assert!(text.parse::<Size>().is_err(), "{text}");
    }
}

#[test]
fn a_size_past_what_a_u64_counts_is_refused() {
    assert!("99999999999TiB".parse::<Size>().is_err());
    assert!("18446744073709551616B".parse::<Size>().is_err());
}

#[test]
fn a_refused_size_gives_one_message_with_examples_and_never_repeats_the_text() {
    let message = "lots\u{1b}[2J".parse::<Size>().unwrap_err();

    assert!(message.contains("1.5GiB"), "{message}");
    assert!(!message.contains("lots"), "{message}");
    assert!(!message.contains('\n'), "{message}");
}

#[test]
fn a_size_prints_bytes_below_one_kibibyte_and_one_decimal_above() {
    assert_eq!(Size(0).to_string(), "0 B");
    assert_eq!(Size(1023).to_string(), "1023 B");
    assert_eq!(Size(1024).to_string(), "1.0 KiB");
    assert_eq!(Size(1536).to_string(), "1.5 KiB");
    assert_eq!(
        Size(5 * 1024 * 1024 * 1024 + 300 * 1024 * 1024).to_string(),
        "5.3 GiB"
    );
    assert_eq!(Size(1024 * 1024 - 1).to_string(), "1.0 MiB");
    assert_eq!(Size(u64::MAX).to_string(), "16.0 EiB");
}

#[test]
fn a_printed_size_parses_back_to_within_its_rounding() {
    let size = Size(1536);

    assert_eq!(size.to_string().replace(' ', "").parse::<Size>(), Ok(size));
}

#[test]
fn a_size_is_its_number_of_bytes_in_json() {
    let mut json = Vec::new();
    crumbkit_codes::Shown::json(&Size(1536), &mut serde_json::Serializer::new(&mut json)).unwrap();

    assert_eq!(json, b"1536");
}

#[test]
fn a_size_serializes_and_has_an_integer_schema_so_a_row_can_hold_one() {
    assert_eq!(serde_json::to_string(&Size(1536)).unwrap(), "1536");
    let schema = schemars::schema_for!(Size);

    assert_eq!(
        schema.get("type").and_then(serde_json::Value::as_str),
        Some("integer")
    );
}

#[test]
fn a_size_with_nine_decimals_past_what_a_u64_counts_is_refused() {
    assert!("99999999.999999999TiB".parse::<Size>().is_err());
}

#[test]
fn a_duration_longer_than_jiff_counts_is_refused() {
    assert!(parse_duration("1000000000000000s").is_err());
}
