//! The quoting of the words of a command line that crumbkit prints.

#[cfg(test)]
mod tests;

/// The characters that stand outside the quoted parts of a word, each after a
/// backslash.
const OUTSIDE: [char; 2] = ['\'', '\\'];

/// Returns `word` as sh, bash, zsh and fish each read it back as one
/// argument: as it is when it holds only ASCII letters, digits and
/// `-_./:,=+@%` and starts with neither `=` nor `%`, and otherwise between
/// single quotes. Each `'` and each `\` of the word stands outside the quoted
/// parts, as `\'` and `\\`, which the four shells read in the same way. An
/// empty word prints as `''`.
///
/// It serves a word without control characters, format characters, or the
/// line and paragraph separators U+2028 and U+2029, which are the characters
/// that [`escaped`](crate::escaped) escapes. crumbkit prints a command line
/// that holds any of them only in JSON. PowerShell and `cmd.exe` quote in
/// other ways, so a line pasted there may need other quoting. A word that
/// holds `=` after its first character, such as `x==ls`, prints bare, and
/// zsh with an option set that is off by default may read it differently.
///
/// A leaf's examples, a [`Call`](crate::Call)'s words and the command
/// lines of crumbkit-aliases quote each word with it, so every command
/// line that crumbkit prints quotes in the same way. crumbkit-test reads
/// such a line back when it follows a recovery.
///
/// ```
/// use crumbkit::help::quote;
///
/// assert_eq!(quote("--author"), "--author");
/// assert_eq!(quote("Jane Austen"), "'Jane Austen'");
/// assert_eq!(quote(r"C:\books"), r"'C:'\\'books'");
/// ```
//
// RUST-10: the quoting suits sh, bash, zsh and fish, which crumbkit's
// supported platforms use. It misses other shells, such as PowerShell or
// cmd.exe, which read single quotes and backslashes differently. A rendering
// for each shell replaces it if crumbkit supports Windows.
#[must_use]
pub fn quote(word: &str) -> String {
    if word.is_empty() {
        return "''".to_owned();
    }
    // A word that starts with `=` or `%` is quoted.
    let plain = !word.starts_with(['=', '%'])
        && word
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_./:,=+@%".contains(c));
    if plain {
        return word.to_owned();
    }
    let mut quoted = String::with_capacity(word.len() + 2);
    for part in word.split_inclusive(OUTSIDE) {
        let text = part.trim_end_matches(OUTSIDE);
        if !text.is_empty() {
            quoted.push('\'');
            quoted.push_str(text);
            quoted.push('\'');
        }
        let sign = &part[text.len()..];
        if !sign.is_empty() {
            quoted.push('\\');
            quoted.push_str(sign);
        }
    }
    quoted
}
