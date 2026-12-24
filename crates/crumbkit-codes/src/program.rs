//! Another program whose commands a next step or a recovery names.

#[cfg(test)]
mod tests;

/// Another program whose commands a `crumbkit::Step` names, such as `git`.
///
/// A step names a command of another program only through a `Program`,
/// which a tool declares as a constant so the check runs at build time, and
/// a step never holds a free command line. The declaration makes the tool's author decide that the
/// tool's guidance depends on that program, and it gives every step that
/// names the program the same spelling.
///
/// ```
/// use crumbkit_codes::Program;
///
/// const GIT: Program = Program::new("git");
/// ```
///
/// A tool's own commands are named with a [`Call`](crate::Call), which crumbkit checks
/// against the tool's command tree, and never with a `Program`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Program {
    /// The word that runs the program, such as `git`.
    name: &'static str,
}

impl Program {
    /// Returns the program that the word `name` runs.
    ///
    /// # Panics
    ///
    /// Panics when `name` is not one word of ASCII letters, digits and the
    /// marks `-`, `_`, `.` and `+`, starting with a letter or a digit. A name
    /// therefore holds no arguments, no path and nothing that a shell would
    /// split or expand, and never reads as a flag. In a constant, the panic
    /// stops the build.
    #[must_use]
    pub const fn new(name: &'static str) -> Self {
        let bytes = name.as_bytes();
        assert!(
            !bytes.is_empty() && bytes[0].is_ascii_alphanumeric(),
            "a program name is one word of ASCII letters, digits, `-`, `_`, `.` and `+`, starting with a letter or a digit"
        );
        let mut at = 1;
        while at < bytes.len() {
            let byte = bytes[at];
            assert!(
                byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'+'),
                "a program name is one word of ASCII letters, digits, `-`, `_`, `.` and `+`, starting with a letter or a digit"
            );
            at += 1;
        }
        Self { name }
    }

    /// Returns the word that runs the program. crumbkit reads it when it
    /// prints a step or a recovery.
    #[doc(hidden)]
    #[must_use]
    pub const fn name(self) -> &'static str {
        self.name
    }
}
