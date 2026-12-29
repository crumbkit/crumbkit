//! How many rows of a screen a text takes, and whether a line is a count
//! line.

/// The columns of one row of a screen.
const COLUMNS: usize = 80;

/// Returns the rows of an 80-column screen that `text` takes: each line
/// counts its characters, without colour codes, divided by 80 and rounded
/// up, and at least one row. A final line feed ends the last line and adds
/// no row.
pub(crate) fn rows(text: &str) -> usize {
    let body = text.strip_suffix('\n').unwrap_or(text);
    if text.is_empty() {
        return 0;
    }
    body.split('\n')
        .map(|line| visible(line).div_ceil(COLUMNS).max(1))
        .sum()
}

/// Returns the number of characters of `line` without its colour codes,
/// which start with `ESC [` and end with a letter.
fn visible(line: &str) -> usize {
    let mut count = 0;
    let mut chars = line.chars();
    while let Some(character) = chars.next() {
        if character == '\u{1b}' {
            for code in chars.by_ref() {
                if code.is_ascii_alphabetic() {
                    break;
                }
            }
        } else if character != '\r' {
            count += 1;
        }
    }
    count
}

/// Reports whether `line` is crumbkit's count line: ``<shown> of
/// <total>[ <noun>]; `<command> --all` prints every one``, ``<shown> of at
/// least <read>[ <noun>]; `<command> --all` prints <read> of them``,
/// ``<shown> <noun>, and more match; `<command> --all` prints every one``
/// or `<read> <noun>, and more match`.
pub(crate) fn is_count_line(line: &str) -> bool {
    let Some((count, rest)) = line.split_once(' ') else {
        return false;
    };
    if count.is_empty() || !count.bytes().all(|byte| byte.is_ascii_digit()) {
        return false;
    }
    match line.split_once("; `") {
        Some((start, end)) => {
            let Some((call, tail)) = end.split_once("` prints ") else {
                return false;
            };
            let names_more = start.ends_with(", and more match") || rest.starts_with("of ");
            let tail_fits = tail == "every one"
                || tail
                    .strip_suffix(" of them")
                    .is_some_and(|read| read.bytes().all(|byte| byte.is_ascii_digit()));
            names_more && tail_fits && call.ends_with(" --all")
        }
        None => line.ends_with(", and more match"),
    }
}
