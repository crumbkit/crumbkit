//! The shell check, which reads a printed command line back through sh,
//! bash, zsh and fish and compares the words that each shell passes on.

use std::io::{ErrorKind, Write as _};
use std::process::{Command, Output, Stdio};
use std::sync::OnceLock;

#[cfg(test)]
mod tests;

/// The environment variable that makes [`check_shell_words`] fail when bash,
/// zsh or fish is not installed. Without it, a missing shell is left out. sh
/// must always be installed.
pub const EVERY_SHELL_VARIABLE: &str = "CRUMBKIT_EVERY_SHELL";

/// A way to read a command line: the shell, its options, and whether it
/// reads the line from standard input after the lines that turn history
/// expansion on.
struct Reader {
    /// The name of the reader in a failure message.
    name: &'static str,
    shell: &'static str,
    options: &'static [&'static str],
    typed: bool,
}

/// Each reader of a command line. The options keep each shell from reading a
/// person's configuration. bash reads the line twice, the second time with
/// history expansion on, as an interactive bash has it.
const READERS: &[Reader] = &[
    Reader {
        name: "sh",
        shell: "sh",
        options: &[],
        typed: false,
    },
    Reader {
        name: "bash",
        shell: "bash",
        options: &["--noprofile", "--norc"],
        typed: false,
    },
    Reader {
        name: "bash with history expansion",
        shell: "bash",
        options: &["--noprofile", "--norc"],
        typed: true,
    },
    Reader {
        name: "zsh",
        shell: "zsh",
        options: &["-f"],
        typed: false,
    },
    Reader {
        name: "fish",
        shell: "fish",
        options: &["--no-config"],
        typed: false,
    },
];

/// The lines that turn history expansion on in a bash that reads its
/// standard input.
const HISTORY: &str = "set -o history\nset -o histexpand\n";

/// Checks that sh, bash, zsh and fish each read the `line` of each case, a
/// command line as a tool prints it, as exactly the case's `words`, and that
/// each shell writes nothing to standard error. bash reads each line a second
/// time with history expansion on. It panics, as a failed test assertion
/// does, and names each shell that read a line as other words.
///
/// The check runs each line after the shell's `printf '%s\0'`, so the shell
/// prints each word that it reads, the line's program first, and the case's
/// `words` start with the program, as `shelf` does in the example below. A
/// line holds no line feed. The shells run with `LC_ALL=C.UTF-8` and without
/// a person's configuration. The check exists only on Unix.
///
/// sh must be installed. A missing bash, zsh or fish is left out, unless
/// [`EVERY_SHELL_VARIABLE`] is set, so a CI job that installs the four
/// shells sets it, and a missing shell then fails the check.
///
/// PowerShell and `cmd.exe` quote in other ways, and the check does not read
/// a line through them.
///
/// ```no_run
/// crumbkit_test::check_shell_words(&[(
///     "shelf books add 'Jane Austen' --tag 'Ceres'\\''s'",
///     &["shelf", "books", "add", "Jane Austen", "--tag", "Ceres's"],
/// )]);
/// ```
///
/// # Panics
///
/// When a shell reads a line as other words or writes to standard error,
/// when sh is missing, when a shell that [`EVERY_SHELL_VARIABLE`] requires
/// is missing, or when the bash that should expand history does not.
pub fn check_shell_words(cases: &[(&str, &[&str])]) {
    let mut differ = Vec::new();
    for reader in READERS {
        if reader.typed && !history_expands() {
            continue;
        }
        for (line, words) in cases {
            let Some(output) = reader.run(&printf_line(line)) else {
                break;
            };
            let read = printed(&output);
            let same = read
                .as_ref()
                .is_ok_and(|read| read.iter().map(String::as_str).eq(words.iter().copied()));
            if !same {
                differ.push(format!("{} reads `{line}` as {read:?}", reader.name));
            }
        }
    }
    assert!(
        differ.is_empty(),
        "a shell reads a command line as other words:\n{}",
        differ.join("\n")
    );
}

/// Returns `line` after `printf '%s\0'`, so the shell prints each word of
/// `line`, its program first, with a NUL byte after it, which no argument can
/// hold.
fn printf_line(line: &str) -> String {
    format!("printf '%s\\0' {line}\n")
}

/// Reports whether a bash with history expansion on, if bash is installed,
/// replaces `!` in a word it takes as unquoted, as the check needs it to. It
/// panics when bash does not, because the check would then show nothing.
fn history_expands() -> bool {
    static EXPANDS: OnceLock<bool> = OnceLock::new();
    *EXPANDS.get_or_init(|| {
        let Some(reader) = READERS.iter().find(|reader| reader.typed) else {
            return false;
        };
        let Some(output) = reader.run("echo a!b\n") else {
            return false;
        };
        assert!(
            printed(&output).is_err(),
            "bash does not expand history here, so the check shows nothing"
        );
        true
    })
}

/// Returns what `output` printed, or what the shell wrote to standard error
/// when it wrote there.
fn printed(output: &Output) -> Result<Vec<String>, String> {
    if !output.stderr.is_empty() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned());
    }
    let text = String::from_utf8_lossy(&output.stdout);
    Ok(text.split_terminator('\0').map(str::to_owned).collect())
}

/// Reports whether a missing shell other than sh fails the check.
fn every_shell_must_run() -> bool {
    #[expect(
        clippy::disallowed_methods,
        reason = "CI tells the check through the environment that it installed every shell"
    )]
    std::env::var_os(EVERY_SHELL_VARIABLE).is_some()
}

impl Reader {
    /// Returns how the shell ended after it read `script`, or `None` when
    /// the shell is not installed and may be left out.
    #[expect(
        clippy::panic,
        reason = "a check reports a shell that it cannot run by panicking, as a failed test assertion does"
    )]
    #[expect(
        clippy::disallowed_methods,
        reason = "no limit: the check reads a command line back through a real shell, which runs one short script that the check wrote and exits; nothing here stops a shell that hangs, so the test then waits until a person or a CI job's time limit stops it (KIT-9)"
    )]
    fn run(&self, script: &str) -> Option<Output> {
        #[expect(
            clippy::disallowed_methods,
            reason = "the check reads a command line back through a real shell"
        )]
        let mut command = Command::new(self.shell);
        command
            .args(self.options)
            .env("LC_ALL", "C.UTF-8")
            .env("HISTFILE", "/dev/null")
            .env_remove("ENV")
            .env_remove("BASH_ENV")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if !self.typed {
            command.args(["-c", script]);
        }
        let mut child = match command.spawn() {
            Ok(child) => child,
            Err(error) if error.kind() == ErrorKind::NotFound => {
                assert!(
                    self.shell != "sh" && !every_shell_must_run(),
                    "{} is not installed",
                    self.shell
                );
                return None;
            }
            Err(error) => panic!("{} does not start: {error}", self.shell),
        };
        let stdin = child.stdin.take();
        if self.typed
            && let Some(mut stdin) = stdin
        {
            stdin
                .write_all(format!("{HISTORY}{script}").as_bytes())
                .unwrap_or_else(|error| panic!("{} does not read: {error}", self.shell));
        }
        Some(
            child
                .wait_with_output()
                .unwrap_or_else(|error| panic!("{} does not end: {error}", self.shell)),
        )
    }
}
