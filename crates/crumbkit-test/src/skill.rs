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
    let mut fence_marker: Option<&str> = None;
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
            let words = split_words(seg);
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
        if let Some(marker) = fence_marker {
            if trimmed.starts_with(marker) && trimmed.trim_end() == marker {
                flush(&mut pending, pending_line, bin, &mut out);
                fence_marker = None;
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
        } else if trimmed.starts_with("```") {
            let lang = trimmed.trim_start_matches('`').trim();
            let lang_word = lang.split_whitespace().next().unwrap_or("");
            in_shell_fence = matches!(
                lang_word,
                "" | "sh" | "bash" | "shell" | "zsh" | "fish" | "console"
            );
            fence_marker = Some("```");
        } else {
            // Also extract inline backtick spans starting with `<bin> `.
            let mut rest = line;
            while let Some(open) = rest.find('`') {
                let after = &rest[open + 1..];
                let Some(close) = after.find('`') else {
                    break;
                };
                let span = after[..close].trim();
                let words = split_words(span);
                if words.first().is_some_and(|w| w == bin) && words.len() > 1 {
                    out.push((line_no, span.to_owned(), words));
                }
                rest = &after[close + 1..];
            }
        }
    }
    flush(&mut pending, pending_line, bin, &mut out);
    out
}

fn is_env_assignment(word: &str) -> bool {
    let Some((name, _)) = word.split_once('=') else {
        return false;
    };
    !name.is_empty()
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        && !name.as_bytes()[0].is_ascii_digit()
}

/// Splits a shell line on unquoted `|`, `&&`, `||`, or `;` and drops inline `#` comments.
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
                '&' if chars.peek() == Some(&'&') => {
                    let _ = chars.next();
                    parts.push(std::mem::take(&mut cur));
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

/// Splits one shell command into words, respecting single and double quotes.
fn split_words(seg: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut cur = String::new();
    let mut in_word = false;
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
                }
                '\\' => {
                    in_word = true;
                    if let Some(next) = chars.next() {
                        cur.push(next);
                    }
                }
                c if c.is_whitespace() => {
                    if in_word {
                        words.push(std::mem::take(&mut cur));
                        in_word = false;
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
        words.push(cur);
    }
    words
}

#[cfg(test)]
mod tests {
    use clap::{Arg, ArgAction, Command};

    use super::check_skill;

    fn sample_cmd() -> Command {
        Command::new("shelf").subcommand(
            Command::new("books").subcommand(
                Command::new("list")
                    .arg(Arg::new("json").long("json").action(ArgAction::SetTrue))
                    .arg(Arg::new("limit").long("limit")),
            ),
        )
    }

    #[test]
    fn valid_skill_commands_pass() {
        let md = "
# Shelf

```sh
$ shelf books list --json --limit 5 | jq .
SHELF_USAGE_LOG=off shelf books list \\
  --limit 10
```
";
        check_skill(&sample_cmd(), md);
    }

    #[test]
    #[should_panic(expected = "line 3")]
    fn unknown_flag_in_skill_fails_naming_line() {
        let md = "```sh\n\nshelf books list --bogus\n```\n";
        check_skill(&sample_cmd(), md);
    }
}
