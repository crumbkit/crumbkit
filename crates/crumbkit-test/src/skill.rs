//! Fast in-process `SKILL.md` verification, replacing `cargo-crumbkit tool-skill check`.

use clap::Command;
use clap::error::ErrorKind;

use crate::tree;

/// Verifies that every invocation of `command`'s binary inside fenced shell
/// code blocks of `markdown` (for example `include_str!("../skill/SKILL.md")`)
/// parses cleanly against `command`.
///
/// Handles `$ ` prompts, `\` line continuations, comments, pipes (`|`), and
/// command chains (`&&`, `||`, `;`). `--help`, `-h`, `--version`, and `-V`
/// count as valid parses.
///
/// # Panics
///
/// Panics naming every line in `markdown` that failed to parse against
/// `command`, or if `markdown` contains no invocations of `command` at all.
pub fn check_skill(command: &Command, markdown: &str) {
    let expanded = tree::expanded(command);
    let command = &*expanded;
    let bin = command.get_name();
    let invocations = extract_invocations(markdown, bin);
    let mut problems = Vec::new();

    if invocations.is_empty() {
        problems.push(format!(
            "SKILL.md contains no fenced `{bin}` command invocations"
        ));
    }

    for (line_no, raw, argv) in invocations {
        match command.clone().try_get_matches_from(&argv) {
            Ok(_) => {}
            Err(err)
                if matches!(
                    err.kind(),
                    ErrorKind::DisplayHelp | ErrorKind::DisplayVersion
                ) => {}
            Err(err) if err.kind() == ErrorKind::ValueValidation && has_placeholder(&argv) => {
                let substituted: Vec<String> = argv
                    .iter()
                    .enumerate()
                    .map(|(i, w)| {
                        if i > 0 && is_placeholder(w) {
                            "1".to_owned()
                        } else {
                            w.clone()
                        }
                    })
                    .collect();
                if let Err(err2) = command.clone().try_get_matches_from(&substituted) {
                    let first_line = err2.to_string();
                    let summary = first_line.lines().next().unwrap_or(&first_line);
                    problems.push(format!("line {line_no}: `{raw}` -> {summary}"));
                }
            }
            Err(err) => {
                let first_line = err.to_string();
                let summary = first_line.lines().next().unwrap_or(&first_line);
                problems.push(format!("line {line_no}: `{raw}` -> {summary}"));
            }
        }
    }

    tree::report("skill rules", &problems);
}

fn is_placeholder(word: &str) -> bool {
    (word.starts_with('<') && word.ends_with('>'))
        || (word.len() >= 2
            && word
                .bytes()
                .all(|b| b.is_ascii_uppercase() || b == b'_' || b == b'-'))
}

fn has_placeholder(argv: &[String]) -> bool {
    argv.iter().skip(1).any(|w| is_placeholder(w))
}

fn extract_invocations(markdown: &str, bin: &str) -> Vec<(usize, String, Vec<String>)> {
    let mut out = Vec::new();
    let mut in_shell_fence = false;
    let mut fence: Option<(char, usize)> = None;
    let mut pending = String::new();
    let mut pending_line = 0usize;

    let flush = |pending: &mut String,
                 pending_line: usize,
                 bin: &str,
                 out: &mut Vec<(usize, String, Vec<String>)>| {
        let trimmed = pending.trim();
        if trimmed.is_empty() {
            pending.clear();
            return;
        }
        for segment in split_shell_chain(trimmed) {
            let seg = segment.trim();
            let seg = seg.strip_prefix("$ ").unwrap_or(seg).trim();
            if seg.is_empty() || seg.starts_with('#') {
                continue;
            }
            let words = strip_redirections(split_words(seg));
            // Skip leading env assignments like `FOO=bar tool ...`.
            let start = words
                .iter()
                .position(|w| !is_env_assignment(w))
                .unwrap_or(words.len());
            let Some(first) = words.get(start) else {
                continue;
            };
            if first == bin {
                out.push((pending_line, seg.to_owned(), words[start..].to_vec()));
            }
        }
        pending.clear();
    };

    for (idx, line) in markdown.lines().enumerate() {
        let line_no = idx + 1;
        let trimmed = line.trim_start();
        if let Some((fence_char, fence_len)) = fence {
            if is_closing_fence(trimmed, fence_char, fence_len) {
                flush(&mut pending, pending_line, bin, &mut out);
                fence = None;
                in_shell_fence = false;
                continue;
            }
            if !in_shell_fence {
                continue;
            }
            if pending.is_empty() {
                if trimmed.is_empty() || trimmed.starts_with('#') {
                    continue;
                }
                pending_line = line_no;
            }
            if let Some(cont) = line.strip_suffix('\\') {
                pending.push_str(cont);
                pending.push(' ');
            } else {
                pending.push_str(line);
                flush(&mut pending, pending_line, bin, &mut out);
            }
        } else if let Some((fence_char, fence_len, lang_word)) = parse_opening_fence(trimmed) {
            in_shell_fence = matches!(
                lang_word,
                "" | "sh" | "bash" | "shell" | "zsh" | "fish" | "console"
            );
            fence = Some((fence_char, fence_len));
        }
    }
    flush(&mut pending, pending_line, bin, &mut out);
    out
}

fn parse_opening_fence(trimmed: &str) -> Option<(char, usize, &str)> {
    let first = trimmed.chars().next()?;
    if first != '`' && first != '~' {
        return None;
    }
    let len = trimmed.bytes().take_while(|&b| b == first as u8).count();
    if len < 3 {
        return None;
    }
    let info = trimmed[len..].trim();
    if first == '`' && info.contains('`') {
        return None;
    }
    let lang_word = info.split_whitespace().next().unwrap_or("");
    Some((first, len, lang_word))
}

fn is_closing_fence(trimmed: &str, fence_char: char, fence_len: usize) -> bool {
    let count = trimmed
        .bytes()
        .take_while(|&b| b == fence_char as u8)
        .count();
    count >= fence_len && trimmed[count..].trim().is_empty()
}

fn is_env_assignment(word: &str) -> bool {
    let Some((name, _)) = word.split_once('=') else {
        return false;
    };
    !name.is_empty()
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        && !name.as_bytes()[0].is_ascii_digit()
}

/// Drops unquoted shell I/O redirections (`> out.json`, `2>&1`, `<in.txt`, etc.)
/// from a split command word list so they are not passed to clap as positional
/// args, while preserving quoted arguments (such as `'>5'`) and `<PLACEHOLDER>`
/// tokens.
fn strip_redirections(words: Vec<(String, bool)>) -> Vec<String> {
    let mut out = Vec::with_capacity(words.len());
    let mut skip_next = false;

    for (word, quoted) in words {
        if skip_next {
            skip_next = false;
            continue;
        }
        if !quoted && !is_placeholder(&word) {
            let body = word.trim_start_matches(|c: char| c.is_ascii_digit());
            if matches!(body, ">" | ">>" | ">|" | "<" | "<>" | "&>" | "&>>") {
                skip_next = true;
                continue;
            }
            if body.starts_with('>') || body.starts_with('<') || body.starts_with("&>") {
                continue;
            }
        }
        out.push(word);
    }
    out
}

/// Splits a shell line on unquoted `|`, `&&`, `||`, `;`, or standalone `&`,
/// and drops inline `#` comments.
fn split_shell_chain(line: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut cur = String::new();
    let mut chars = line.chars().peekable();
    let mut quote: Option<char> = None;

    while let Some(c) = chars.next() {
        match quote {
            Some(q) => {
                if c == '\\' && q == '"' {
                    cur.push(c);
                    if let Some(next) = chars.next() {
                        cur.push(next);
                    }
                } else {
                    if c == q {
                        quote = None;
                    }
                    cur.push(c);
                }
            }
            None => match c {
                '\'' | '"' => {
                    quote = Some(c);
                    cur.push(c);
                }
                '#' if cur.is_empty() || cur.ends_with(char::is_whitespace) => break,
                ';' => {
                    parts.push(std::mem::take(&mut cur));
                }
                '|' => {
                    if chars.peek() == Some(&'|') {
                        let _ = chars.next();
                    }
                    parts.push(std::mem::take(&mut cur));
                }
                '&' => {
                    if chars.peek() == Some(&'&') {
                        let _ = chars.next();
                        parts.push(std::mem::take(&mut cur));
                    } else if chars.peek() == Some(&'>') || cur.ends_with(['>', '<']) {
                        // Part of a redirection such as `&>out` or `2>&1`.
                        cur.push(c);
                    } else {
                        // Standalone background terminator `&`.
                        parts.push(std::mem::take(&mut cur));
                    }
                }
                _ => cur.push(c),
            },
        }
    }
    if !cur.trim().is_empty() {
        parts.push(cur);
    }
    parts
}

/// Splits one shell command into `(word, was_quoted)` pairs, respecting single
/// and double quotes.
fn split_words(seg: &str) -> Vec<(String, bool)> {
    let mut words = Vec::new();
    let mut cur = String::new();
    let mut in_word = false;
    let mut was_quoted = false;
    let mut chars = seg.chars().peekable();
    let mut quote: Option<char> = None;

    while let Some(c) = chars.next() {
        match quote {
            Some(q) => {
                if c == '\\'
                    && q == '"'
                    && let Some(next) = chars.next()
                {
                    cur.push(next);
                } else if c == q {
                    quote = None;
                } else {
                    cur.push(c);
                }
            }
            None => match c {
                '\'' | '"' => {
                    quote = Some(c);
                    in_word = true;
                    was_quoted = true;
                }
                '\\' => {
                    in_word = true;
                    was_quoted = true;
                    if let Some(next) = chars.next() {
                        cur.push(next);
                    }
                }
                c if c.is_whitespace() => {
                    if in_word {
                        words.push((std::mem::take(&mut cur), was_quoted));
                        in_word = false;
                        was_quoted = false;
                    }
                }
                _ => {
                    in_word = true;
                    cur.push(c);
                }
            },
        }
    }
    if in_word {
        words.push((cur, was_quoted));
    }
    words
}

#[cfg(test)]
mod tests {
    use clap::{Arg, ArgAction, Command};

    use super::check_skill;

    fn sample_cmd() -> Command {
        Command::new("shelf").subcommand(
            Command::new("books")
                .subcommand(
                    Command::new("list")
                        .arg(Arg::new("json").long("json").action(ArgAction::SetTrue))
                        .arg(Arg::new("limit").long("limit"))
                        .arg(Arg::new("where").long("where")),
                )
                .subcommand(Command::new("show").arg(Arg::new("id").required(true))),
        )
    }

    #[test]
    fn valid_skill_commands_pass() {
        let md = "
# Shelf

Use `shelf books` to browse the catalogue.

```sh
$ shelf books list --json --limit 5 | jq .
SHELF_USAGE_LOG=off shelf books list \\
  --limit <N> --where '>5' > out.json 2>&1 &
shelf books show <ID>
```

````bash
shelf books list --json
```
nested triple backticks do not close a 4-backtick fence
```
````

~~~sh
shelf books list --limit 3 2>/dev/null
~~~
";
        check_skill(&sample_cmd(), md);
    }

    #[test]
    #[should_panic(expected = "line 3")]
    fn unknown_flag_in_skill_fails_naming_line() {
        let md = "```sh\n\nshelf books list --bogus\n```\n";
        check_skill(&sample_cmd(), md);
    }

    #[test]
    #[should_panic(expected = "line 2")]
    fn tilde_fence_checks_invocations() {
        let md = "~~~sh\nshelf books list --bogus\n~~~\n";
        check_skill(&sample_cmd(), md);
    }

    #[test]
    #[should_panic(expected = "line 2")]
    fn unexpected_placeholder_argument_is_not_dropped_as_redirection() {
        let md = "```sh\nshelf books list <EXTRA>\n```\n";
        check_skill(&sample_cmd(), md);
    }
}
