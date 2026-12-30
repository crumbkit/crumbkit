//! The writers that a tool's output goes to, and the one place that maps
//! what each piece of output is to a stream (ADR-0128).

use std::io::{self, BufRead, Empty, IsTerminal as _, Stderr, StdinLock, StdoutLock, Write};

#[cfg(test)]
use self::colour::{
    ColorVariables, clicolor_off, color_forced, color_off, term_dumb, wants_styles,
};
pub(crate) use self::colour::{stderr_styles, stdout_styles};
use self::role::{Deliver, Message, Role};
use crate::printable::Printable;

mod colour;
pub(crate) mod role;
#[cfg(test)]
mod tests;

/// The destination of a tool's output, and the source of a caller's answer
/// to a question: a writer for standard output, a writer for standard
/// error and a reader for standard input.
///
/// crumbkit names what each piece of output is, and the sink chooses the
/// stream, the styling and the width from that. The run's result goes to
/// the output writer: the rows or the document of a command, help, the
/// version, a topic, a completion answer, and a failure document in JSON
/// form. Every message about the run goes to the error writer: a refusal,
/// the text form of a failure, a note, the dry-run line, a question, a
/// picker's echo, a debug build's warning and the report of a failed write.
///
/// [`finish`](crate::finish) writes to the process's standard streams. Tests
/// build a sink over in-memory writers and pass it to
/// [`finish_to`](crate::finish_to), so they read what a tool would print
/// without running it.
///
/// ```
/// let mut out = Vec::new();
/// let mut err = Vec::new();
/// let sink = crumbkit::Sink::new(&mut out, &mut err);
/// ```
///
/// A sink from [`Sink::new`] reads no input and is not interactive, so
/// [`Run::confirm_to`](crate::Run::confirm_to) never asks a question
/// through it. A test of a question builds the sink with
/// [`Sink::with_input`].
///
/// A sink also says whether its output writer wants styles, which
/// [`Sink::styled`] sets and [`parse_to`](crate::parse_to) reads when it
/// prints help or the version. A sink asks for no styles until
/// `Sink::styled` asks for them, so a test or a pipe receives plain text.
///
/// A sink says separately whether its error writer wants styles, which
/// [`Sink::styled_errors`] sets. A refusal, the group page printed for it, a
/// failure and a `Next:` line carry styles only then, and every other message
/// prints as plain text. A sink from [`Sink::new`] or [`Sink::with_input`]
/// wants no error styles (ADR-0131, ADR-0316).
#[derive(Debug)]
pub struct Sink<O, E, I = Empty> {
    /// Receives each piece of output whose role is the result.
    out: O,
    /// Receives each piece of output whose role is a message.
    err: E,
    /// Holds the caller's answers to questions.
    input: I,
    /// Whether a person can answer a question: standard input and standard
    /// error are both terminals, and no coding agent runs the tool.
    interactive: bool,
    /// Whether the result is written with clap's styles, as a terminal
    /// shows them, or `None` when the caller has not said. A sink says no
    /// styles while it is `None`, and a parse over the standard streams may
    /// decide for itself.
    styled: Option<bool>,
    /// Whether a refusal, its group page, a failure and a note are written
    /// with styles, or `None` when the caller has not said (ADR-0316).
    styled_errors: Option<bool>,
    /// Whether the writers are the process's standard streams, which only
    /// `Sink::standard` sets. Help for a styled sink then prints
    /// through clap's `Error::print`, and a picker uses the process's
    /// streams.
    standard: bool,
    /// The number of columns that a text table in the result fits, or
    /// `None` when it prints unfitted (ADR-0121).
    width: Option<usize>,
    /// The bytes of the result that the output writer took.
    result_bytes: u64,
}

impl<O: Write, E: Write> Sink<O, E> {
    /// Returns a sink that writes the result to `out` and error lines to
    /// `err`, and reads no input.
    #[must_use]
    pub const fn new(out: O, err: E) -> Self {
        Self {
            out,
            err,
            input: io::empty(),
            interactive: false,
            styled: None,
            styled_errors: None,
            standard: false,
            width: None,
            result_bytes: 0,
        }
    }
}

impl<O: Write, E: Write, I: BufRead> Sink<O, E, I> {
    /// Returns a sink that writes the result to `out` and error lines to
    /// `err`, and reads answers from `input`. `interactive` says whether a
    /// person can answer a question, as when standard input and standard
    /// error are both terminals.
    ///
    /// ```
    /// let mut out = Vec::new();
    /// let mut err = Vec::new();
    /// let sink = crumbkit::Sink::with_input(&mut out, &mut err, &b"y\n"[..], true);
    /// ```
    #[must_use]
    pub const fn with_input(out: O, err: E, input: I, interactive: bool) -> Self {
        Self {
            out,
            err,
            input,
            interactive,
            styled: None,
            styled_errors: None,
            standard: false,
            width: None,
            result_bytes: 0,
        }
    }
}

impl<O, E, I> Sink<O, E, I> {
    /// Sets whether the result wants styles: clap's styles in help, such as
    /// bold headings and literals, and the styles of a text table's cells.
    /// With `styled`, [`parse_to`](crate::parse_to) writes help to the output
    /// writer with the ANSI escape codes that clap's `Error::print` writes at
    /// a terminal, and otherwise it writes plain text. The version and a topic
    /// carry no styles, so they print as plain text either way.
    ///
    /// A tool that owns its output streams decides it, for example from
    /// whether its writer is a terminal, and honours `NO_COLOR` itself:
    /// crumbkit writes the styles whenever the sink asks for them. clap
    /// renders styles only with its `color` feature, and crumbkit writes
    /// them only with its own `color` feature, which turns clap's on.
    /// Without it, a styled sink receives plain text. This setting covers
    /// the result alone. [`Sink::styled_errors`] decides the styles of a
    /// refusal, a failure and a `Next:` line on the error writer, and every
    /// other message prints as plain text (ADR-0131, ADR-0316).
    ///
    /// The same flag makes [`finish_to`](crate::finish_to) write the
    /// styles that [`Row::cell_style`](crate::Row::cell_style) gives the
    /// cells of a text table. crumbkit writes those escape codes itself,
    /// with or without the `color` feature (ADR-0150).
    ///
    /// [`parse`](crate::parse), [`parse_from`](crate::parse_from),
    /// [`parse_to`](crate::parse_to) and
    /// [`try_parse_to`](crate::try_parse_to) with a sink from
    /// [`Sink::standard`] style help for that one parse when standard output
    /// is a terminal and the tool record keeps terminal detection on, unless
    /// the caller has called this setter, so `Sink::standard().styled(false)`
    /// keeps help plain. [`finish`](crate::finish) asks for cell styles under
    /// the rule that [`Sink::styled_errors`] describes for `parse`, applied
    /// to standard output.
    ///
    /// ```
    /// let sink = crumbkit::Sink::new(Vec::new(), Vec::new()).styled(true);
    /// assert!(sink.is_styled());
    /// ```
    #[must_use]
    pub const fn styled(mut self, styled: bool) -> Self {
        self.styled = Some(styled);
        self
    }

    /// Reports whether the result wants styles in help and in a text
    /// table's cells, which [`Sink::styled`] sets. A new sink asks for none.
    #[must_use]
    pub const fn is_styled(&self) -> bool {
        matches!(self.styled, Some(true))
    }

    /// Sets whether the error writer wants styles. With `styled`, a
    /// refusal's text carries clap's styles, as clap's own error does, and
    /// so does the group page printed in its place (ADR-0131). In a
    /// failure's text, the `error:` label is bold red, a command on a
    /// `help:` line is bold and the `code:` line is dim. The commands under
    /// a `Next:` line are bold (ADR-0316). Stripping the escape codes leaves
    /// the plain bytes. Every other message prints as plain text whatever
    /// this says.
    ///
    /// The setter checks no terminal, as [`Sink::styled`] checks none. A
    /// tool that owns its error stream decides it, for example from whether
    /// standard error is a terminal, and honours `NO_COLOR` itself:
    /// crumbkit writes the styles whenever the sink asks for them. A
    /// refusal needs crumbkit's `color` feature, which turns clap's on, and
    /// prints as plain text without it.
    ///
    /// A sink from [`Sink::standard`] whose caller has not called this
    /// setter decides for itself when it prints a refusal, a failure or a
    /// `Next:` line, except that a refusal from [`parse_to`](crate::parse_to)
    /// or [`Run::new`](crate::Run::new) stays plain. It asks for styles when
    /// `CLICOLOR_FORCE` is set, or when standard error is a terminal whose
    /// `TERM` is not `dumb` and `CLICOLOR` is not `0`. It never asks for
    /// them under `NO_COLOR`, with the command's `ColorChoice` set to
    /// `Never` or with the tool record's terminal detection off (ADR-0133).
    ///
    /// ```
    /// let sink = crumbkit::Sink::new(Vec::new(), Vec::new()).styled_errors(true);
    /// assert!(sink.is_styled_errors());
    /// assert!(!sink.is_styled());
    /// ```
    #[must_use]
    pub const fn styled_errors(mut self, styled: bool) -> Self {
        self.styled_errors = Some(styled);
        self
    }

    /// Reports whether the error writer wants styles for a refusal, a
    /// failure and a `Next:` line, which [`Sink::styled_errors`] sets. A new
    /// sink asks for none.
    #[must_use]
    pub const fn is_styled_errors(&self) -> bool {
        matches!(self.styled_errors, Some(true))
    }

    /// Sets `width`, the number of columns that a text table in the result
    /// fits. With `Some(width)`, [`finish_to`](crate::finish_to) narrows a
    /// text table wider than `width` and cuts its cells, except in the
    /// columns that [`Row::UNCUT_COLUMNS`](crate::Row::UNCUT_COLUMNS)
    /// names, and the output budget still counts the unfitted table. With
    /// `None`, the table prints unfitted. A width narrower than the headers
    /// and the uncut columns together, such as `Some(0)`, leaves the table
    /// unfitted, as a terminal that narrow does. JSON, prose, bytes, a
    /// row's own text line, a stream, help and every message print the
    /// same bytes whatever the width (ADR-0121, ADR-0134).
    ///
    /// The setter checks no terminal, as [`Sink::styled`] checks none. A
    /// tool that owns its output stream decides it, for example from the
    /// width of the terminal that standard output is. [`finish`](crate::finish)
    /// gives its sink that width when the tool record keeps terminal detection
    /// on. A sink from [`Sink::new`] or [`Sink::with_input`] has no width.
    ///
    /// ```
    /// let sink = crumbkit::Sink::new(Vec::new(), Vec::new()).fitted(Some(80));
    /// assert_eq!(sink.fitted_width(), Some(80));
    /// assert!(!sink.is_styled());
    /// ```
    #[must_use]
    pub const fn fitted(mut self, width: Option<usize>) -> Self {
        self.width = width;
        self
    }

    /// Returns the number of columns that a text table in the result fits,
    /// which [`Sink::fitted`] sets, or `None` when the table prints
    /// unfitted. A new sink has no width.
    #[must_use]
    pub const fn fitted_width(&self) -> Option<usize> {
        self.width
    }

    /// Returns the number of bytes of the result that the output writer
    /// took, which `finish` reports to the observer (ADR-0057).
    pub(crate) const fn result_bytes(&self) -> u64 {
        self.result_bytes
    }

    /// Reports whether the sink is over the process's standard streams, as
    /// `Sink::standard` makes it.
    pub(crate) const fn is_standard(&self) -> bool {
        self.standard
    }

    /// Runs `body` with the styles that `detects` decides, when the sink is
    /// over the process's standard streams and the caller has not called
    /// [`Sink::styled`], and leaves the sink as it was afterwards. Any other
    /// sink keeps what the caller set.
    pub(crate) fn following_terminal<T>(
        &mut self,
        detects: impl FnOnce() -> bool,
        body: impl FnOnce(&mut Self) -> T,
    ) -> T {
        if !self.standard || self.styled.is_some() {
            return body(self);
        }
        self.styled = Some(detects());
        let result = body(self);
        self.styled = None;
        result
    }

    /// Reports whether a person can answer a question through the sink.
    pub(crate) const fn is_interactive(&self) -> bool {
        self.interactive
    }

    /// Returns a sink over the writers of this one, which asks for the same
    /// styles and width and reads no input.
    pub(crate) const fn by_ref(&mut self) -> Sink<&mut O, &mut E> {
        Sink {
            out: &mut self.out,
            err: &mut self.err,
            input: io::empty(),
            interactive: false,
            styled: self.styled,
            styled_errors: self.styled_errors,
            standard: false,
            width: self.width,
            result_bytes: 0,
        }
    }

    /// Returns a sink that writes the result to `buffer` and every message
    /// to this sink's error writer, as a stream collects a refusal's
    /// document into its line before it sends the line.
    pub(crate) const fn buffering_result<'a>(
        &'a mut self,
        buffer: &'a mut Vec<u8>,
    ) -> Sink<&'a mut Vec<u8>, &'a mut E> {
        Sink {
            out: buffer,
            err: &mut self.err,
            input: io::empty(),
            interactive: false,
            styled: self.styled,
            styled_errors: self.styled_errors,
            standard: false,
            width: self.width,
            result_bytes: 0,
        }
    }
}

/// The stream that a piece of output goes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Writer {
    /// The output writer, which is standard output in `Sink::standard`.
    Output,
    /// The error writer, which is standard error in `Sink::standard`.
    Error,
}

/// Returns the stream that output with `role` goes to: the result to the
/// output writer, and every message to the error writer (ADR-0049,
/// OUTPUT-1). This is the one place that maps a role to a stream.
const fn writer_of(role: Role) -> Writer {
    match role {
        Role::Result => Writer::Output,
        Role::Message(_) => Writer::Error,
    }
}

impl<O: Write, E, I> Sink<O, E, I> {
    /// Writes `bytes` as a piece of the result to the output writer,
    /// counts the bytes that the writer took, and flushes it. A sink whose
    /// error writer cannot be written, as the sink of a completion answer
    /// may be, delivers its result here.
    pub(crate) fn deliver_result(&mut self, bytes: &[u8]) -> io::Result<()> {
        let mut counting = Counting {
            inner: &mut self.out,
            bytes: &mut self.result_bytes,
        };
        counting.write_all(bytes)?;
        self.out.flush()
    }
}

impl<O: Write, E: Write, I> Sink<O, E, I> {
    /// Writes `bytes` to the writer of `role` and flushes it. Only the two
    /// methods of `Deliver` call it, so a message reaches it as `Printable`.
    fn deliver(&mut self, role: Role, bytes: &[u8]) -> io::Result<()> {
        match writer_of(role) {
            Writer::Output => self.deliver_result(bytes),
            Writer::Error => self.err.write_all(bytes).and_then(|()| self.err.flush()),
        }
    }

    /// Writes `question` as a prompt and returns the sink's input, which
    /// the answer is read from. A prompt that cannot be written leaves the
    /// answer to the input.
    pub(crate) fn ask(&mut self, question: &Printable) -> &mut I {
        let _ = self.message(Message::Prompt, question);
        &mut self.input
    }

    /// Returns the sink's input and the writer of a prompt, which a picker
    /// writes its question to while it reads the answer. The tool can bring
    /// its own picker, which escapes what it writes itself.
    pub(crate) fn dialogue(&mut self) -> (&mut I, &mut dyn Write) {
        let writer: &mut dyn Write = match writer_of(Role::Message(Message::Prompt)) {
            Writer::Output => &mut self.out,
            Writer::Error => &mut self.err,
        };
        (&mut self.input, writer)
    }
}

impl<O: Write, E: Write, I> Deliver for Sink<O, E, I> {
    fn result(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.deliver(Role::Result, bytes)
    }

    fn message(&mut self, kind: Message, text: &Printable) -> io::Result<()> {
        self.deliver(Role::Message(kind), text.as_bytes())
    }

    fn styles(&self, role: Role) -> bool {
        match role {
            Role::Result => self.is_styled(),
            // The other messages print plain text (ADR-0131, ADR-0316).
            Role::Message(
                Message::Refusal | Message::RefusalHelp | Message::Failure | Message::Note,
            ) => self.is_styled_errors(),
            Role::Message(_) => false,
        }
    }

    fn width(&self, role: Role) -> Option<usize> {
        match role {
            Role::Result => self.width,
            Role::Message(_) => None,
        }
    }
}

/// A writer that passes every write to `inner` and adds the bytes that
/// `inner` took to `bytes`.
struct Counting<'a, W> {
    /// The writer that receives the bytes.
    inner: &'a mut W,
    /// The count that the bytes are added to.
    bytes: &'a mut u64,
}

impl<W: Write> Write for Counting<'_, W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let written = self.inner.write(buf)?;
        *self.bytes += written as u64;
        Ok(written)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

impl Sink<StdoutLock<'static>, Stderr> {
    /// Returns a sink over the process's standard output and standard error.
    /// This is the only place in crumbkit that opens the standard streams
    /// (RUST-4). A crate that prints a response without `finish`, such as
    /// crumbkit-child, prints through it, so it opens no stream itself.
    ///
    /// The sink asks for no styles of the result. [`try_parse_to`](crate::try_parse_to)
    /// styles help for one parse when standard output is a terminal and the
    /// tool record keeps terminal detection on, and leaves the sink unstyled
    /// afterwards. [`Sink::styled`] decides the styles in place of that rule,
    /// and [`Sink::styled_errors`] says when a message has them.
    #[must_use]
    pub fn standard() -> Self {
        #[expect(
            clippy::disallowed_methods,
            reason = "the sink owns standard output and locks it once for the whole result"
        )]
        let out = io::stdout().lock();
        #[expect(
            clippy::disallowed_methods,
            reason = "the sink owns standard error, where crumbkit prints a failure and reports a failed write or a bad flag"
        )]
        let err = io::stderr();
        let mut sink = Self::new(out, err);
        sink.standard = true;
        sink
    }
}

impl Sink<StdoutLock<'static>, Stderr, StdinLock<'static>> {
    /// Returns a sink over the process's standard output, standard error and
    /// standard input, which is interactive when standard input and standard
    /// error are both terminals and no coding agent runs the tool (ADR-0043).
    /// Only a question reads standard input, so only
    /// [`Run::confirm`](crate::Run::confirm) and a picker lock it, and
    /// a run that asks nothing leaves it unlocked and detects no agent.
    pub(crate) fn standard_with_input() -> Self {
        let Sink { out, err, .. } = Sink::standard();
        #[expect(
            clippy::disallowed_methods,
            reason = "the sink owns standard input, where a person answers a question"
        )]
        let input = io::stdin().lock();
        let terminals = input.is_terminal() && err.is_terminal();
        let interactive =
            crate::agent::person_can_answer(terminals, || crate::agent::detect().is_some());
        Self::with_input(out, err, input, interactive)
    }
}

/// Reports whether the process's standard output is a terminal, which
/// [`try_parse_to`](crate::try_parse_to) reads for a standard sink to decide whether help
/// and the version are styled.
pub(crate) fn stdout_is_terminal() -> bool {
    #[expect(
        clippy::disallowed_methods,
        reason = "the sink owns standard output, and help needs to know whether it is a terminal"
    )]
    let out = io::stdout();
    out.is_terminal()
}

/// Reports whether the process's standard error is a terminal, which
/// [`Run::progress_allowed`](crate::Run::progress_allowed) reads.
pub(crate) fn stderr_is_terminal() -> bool {
    #[expect(
        clippy::disallowed_methods,
        reason = "the sink owns standard error, and progress needs to know whether it is a terminal"
    )]
    let err = io::stderr();
    err.is_terminal()
}

/// Returns the number of columns of the terminal that the process's standard
/// output is, which `finish` fits a text table to (ADR-0121), or `None` when
/// standard output is not a terminal or the terminal reports a width of 0.
pub(crate) fn stdout_width() -> Option<usize> {
    #[expect(
        clippy::disallowed_methods,
        reason = "the sink owns standard output, and a text table needs the width of its terminal"
    )]
    let out = io::stdout();
    if !out.is_terminal() {
        return None;
    }
    terminal_width(&out)
}

/// Returns the number of columns that the terminal `out` reports, or `None`
/// when it reports 0, as a pseudo-terminal whose size was never set does.
#[cfg(unix)]
fn terminal_width(out: &io::Stdout) -> Option<usize> {
    let size = rustix::termios::tcgetwinsize(out).ok()?;
    (size.ws_col > 0).then(|| usize::from(size.ws_col))
}

/// Returns `None`, because crumbkit reads no terminal width outside Unix.
///
/// RUST-10: Windows reports a console's width only through the console
/// API, which needs `unsafe` code or a new crate such as windows-sys
/// (ADR-0003), so a text table on Windows prints unfitted. A call to
/// `GetConsoleScreenBufferInfo` replaces this when a tool needs fitted
/// tables there.
#[cfg(not(unix))]
const fn terminal_width(_out: &io::Stdout) -> Option<usize> {
    None
}
