//! The process's one recorder, which collects what `parse`, `finish`, an
//! alias and the tool report during a run, and writes the run's line once.

use std::cell::Cell;
use std::ffi::OsString;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, TryLockError};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use super::caller::{self, Caller};
use super::context::{self, Context};
use super::facts::Extensions;
use super::file::{self, LIMITS, Limits};
use super::key;
use super::observer::UsageLog;
use super::platform;
use super::program::Program;
use super::record::{self, Hash, Help, Name, Record, Run};
use super::shape;
use super::switch;
use clap::Command;
use crumbkit::events::TraceIds;
use crumbkit::{Code, CodeBuf, Spelling, ToolName};

mod signals;
#[cfg(test)]
mod tests;

/// The recorder of this process. A poisoned lock counts as no recorder.
static RECORDER: Mutex<State> = Mutex::new(State::Idle);

/// Whether a `start` in this process has already tried to install the usage
/// log's observer, so a later `start` installs it no second time and the
/// recorder hears each report once.
static OBSERVING: AtomicBool = AtomicBool::new(false);

thread_local! {
    /// Whether this thread is running the change that [`update`] applies,
    /// and so holds a recorder's lock.
    static CHANGING: Cell<bool> = const { Cell::new(false) };
}

/// Whether the signal thread has taken SIGINT, SIGTERM or both. On Unix it
/// leaves out one that the process started with ignored, so a tool started
/// with SIGINT ignored sets this flag when the thread takes SIGTERM alone.
/// The flag then still tells a child hand-over to install no SIGINT
/// handler, so SIGINT stays ignored.
static LISTENS: AtomicBool = AtomicBool::new(false);

/// The most tolerated codes that one line holds. A run that reports more
/// distinct codes keeps the first eight, so the line stays within its
/// limit of 1 KiB.
const MAX_TOLERATED: usize = 8;

/// How long the main thread or the signal thread waits for a line that the
/// other thread is writing, before `main` returns or the signal takes
/// effect, and how long the signal thread waits for the recorder's lock
/// while the tool's change holds it. A write waits at most 100 ms for the
/// file's lock, and a trim reads at
/// most about 10 MB and writes 5 MB, which takes a few milliseconds from the
/// page cache, so 500 ms covers the lock wait and a trim on a disk that
/// reads and writes about 40 MB a second. A person who presses Ctrl-C waits
/// at most this long for the tool to end.
const LINE_WAIT: Duration = Duration::from_millis(500);

/// Where the process's recorder is in its life.
#[expect(
    clippy::large_enum_variant,
    reason = "the one `State` lives in a static and never moves, so its size costs nothing"
)]
enum State {
    /// No `start` has run.
    Idle,
    /// `start` ran, and the run's line is not written yet.
    Recording(Recorder),
    /// A thread took the recorder and is writing the run's line.
    Writing,
    /// The run's line is written, or was dropped.
    Written,
}

/// What the usage log knows about the run so far.
pub(super) struct Recorder {
    /// The name of the tool's root command, which `parse` gives. A run
    /// without it writes no line.
    tool: Option<Name>,
    /// The tool's version, when its command has one.
    version: Option<Name>,
    /// When `start` ran.
    started: Instant,
    /// The run's trace context, which `start` reads.
    context: Context,
    /// The words after the tool's name, which the line holds only as a
    /// keyed hash.
    pub(super) words: Vec<OsString>,
    /// How the tool spells its failure codes, which `parse` gives.
    spelling: Option<Spelling>,
    /// The distinct codes of the failures that the tool recovered from, in
    /// the order it reported them, at most [`MAX_TOLERATED`]. Each is an
    /// owned copy, because a reported code may borrow text that is gone
    /// before the run ends.
    tolerated: Vec<CodeBuf>,
    /// What the run reported.
    pub(super) run: Run,
    /// Whether a signal ended a child that held the terminal, which the
    /// observer reports. The line then says that the run was interrupted.
    pub(super) signalled: bool,
    /// The tool's own extensions of the record, which [`crate::extend`]
    /// changes.
    pub(super) extensions: Extensions,
    /// The program that marked the run with the tool's `<TOOL>_PROGRAM`
    /// variable, which the recorder reads once `parse` gives it the tool's
    /// name.
    pub(super) program: Option<Program>,
}

/// The guard that [`start`] returns. It writes the run's line when it
/// drops, at the end of `main`, after the tool's output is flushed.
///
/// The guard of a second `start` in one process does nothing.
#[derive(Debug)]
#[must_use = "the guard writes the run's line when it drops, so a guard dropped at once records nothing"]
pub struct Log {
    /// Whether this guard's `start` installed the recorder.
    active: bool,
}

impl Drop for Log {
    fn drop(&mut self) {
        if self.active {
            write(&RECORDER, false);
        }
    }
}

/// Starts the usage log of this run and returns the guard that writes its
/// line.
///
/// A tool's `main` calls it first and keeps the guard until `main` returns:
///
/// ```no_run
/// # use std::process::ExitCode;
/// # fn run() -> ExitCode { ExitCode::SUCCESS }
/// fn main() -> ExitCode {
///     let _log = crumbkit_usage::start();
///     run()
/// }
/// ```
///
/// `start` notes the time, reads the caller's trace context from
/// TRACEPARENT and TRACESTATE, and installs the process's recorder, which
/// `parse`, `finish` and [`crumbkit::events::aliased`] report to. `parse`
/// gives the recorder the tool's name and version from the command it
/// parses against, so a run that ends before it reaches `parse` writes no
/// line. `start` also starts the thread that writes the line with
/// `"interrupted": true` when the run ends on SIGINT or SIGTERM, and then
/// lets the signal end the process as it would have. On Windows the thread
/// takes only SIGINT, and the process then ends with the exit code that
/// Ctrl-C gives, `STATUS_CONTROL_C_EXIT`.
///
/// When another observer already handles the interrupt, as crumbkit's
/// `interrupt` owner does after `install`, `start` starts no signal thread,
/// so the owner stays the only handler that ends the process. The line is
/// then written when the run ends normally, and a signal that ends the run
/// leaves no line unless the tool used [`start_under`].
///
/// The thread replaces the default action of both signals for the whole
/// process. A handler that the tool installs later through signal-hook runs
/// beside the thread, which still ends the process. A handler that replaces
/// the signal's action directly, as the ctrlc crate does, removes the
/// thread's listener, and the line then records the tool's exit without
/// `interrupted`. A tool that must end on a signal through its own code
/// calls [`start_under`] in place of `start`.
///
/// The run joins the caller's trace when TRACEPARENT is valid, and starts a
/// new trace otherwise, as [`crumbkit::trace`] describes. The random ids come
/// from the operating system, and a run whose ids cannot be read installs no
/// recorder, so it writes no line and gives its children no variables.
///
/// `start` installs the usage log as one of the process's observers with
/// [`crumbkit::events::observe`], beside any observer that the tool installed
/// before it. `observe` installs nothing in a run that answers a shell's
/// completion request, so a Tab press writes no line (ADR-0048), and
/// nothing when the process already holds four observers. A run that then
/// installs no observer installs no recorder either, and its guard writes
/// nothing. Only the first `start` in a process installs the observer, so
/// a second `start` installs nothing and its guard writes nothing.
///
/// The line goes to `usage.jsonl` in the tool's directory under the XDG
/// state directory, such as `~/.local/state/shelf/usage.jsonl`. On Windows
/// the directory is `XDG_STATE_HOME` when it is an absolute path, and
/// otherwise `%LOCALAPPDATA%`, such as
/// `C:\Users\me\AppData\Local\shelf\usage.jsonl`. Any failure
/// drops the line without a word, and recording never changes the tool's
/// output or exit code (ADR-0029).
///
/// Setting the tool's own `<TOOL>_USAGE_LOG` variable, such as
/// `SHELF_USAGE_LOG`, to a value other than `1`, `on`, `true` or `yes`, such
/// as `off`, turns the log off. The variable is named after the tool, so
/// `parse` reads it when it gives the recorder the tool's name, and the run
/// then drops its recorder: it writes no line, creates no directory and
/// gives its children no trace variables. The observer and the signal
/// thread start before the variable is read and stay for the rest of the
/// run, and a signal then ends the run without a line (ADR-0280).
pub fn start() -> Log {
    let log = begin();
    if log.active && !crumbkit::events::handles_interrupt() {
        signals::watch_signals();
    }
    log
}

/// Starts the usage log as [`start`] does, but starts no signal thread and
/// takes no signal. A tool whose own code ends it on a signal calls this
/// in place of `start`, and writes the line from that code.
///
/// `start_under` calls `register` once, on the first [`start`] or
/// `start_under` that installs the recorder, with a function that writes
/// the line with `"interrupted": true`. That function waits at most 500 ms
/// for the recorder's lock, does nothing once the line is written, runs on
/// any ordinary thread, and must not run inside a signal handler. A run
/// that installs no recorder never calls `register`.
///
/// On Unix a tool that uses crumbkit-process's `forward` feature passes
/// `forward::clean_up`, so the forwarder ends the tool and writes the line
/// as a clean-up. The line is the first clean-up only when `start_under`
/// runs before anything else registers one, because the clean-ups run in
/// the order that they were registered:
///
/// ```ignore
/// use crumbkit_process::forward;
///
/// let _log = crumbkit_usage::start_under(forward::clean_up);
/// forward::install()?;
/// ```
///
/// The forwarder holds the list of live children while it runs the
/// clean-ups, so an [`Extension`](crate::Extension)'s `write` must not start
/// a run with `Scope::Group` or `Scope::Session` under this setup.
///
/// A tool that uses crumbkit's `interrupt` feature passes
/// `crumbkit::interrupt::clean_up` in the same way, and calls
/// `crumbkit::interrupt::install` after `start_under`.
///
/// A tool that calls plain `start` beside `forward::install` has two handlers
/// that each end it on the same signal, and neither crate can see the
/// other. The tool can then end before its child groups have stopped, or
/// with no line (ADR-0179).
pub fn start_under(register: impl FnOnce(fn())) -> Log {
    let log = begin();
    if log.active {
        register(write_interrupted);
    }
    log
}

/// The function that [`start_under`] registers.
fn write_interrupted() {
    write(&RECORDER, true);
}

/// The body that [`start`] and [`start_under`] share: it notes the time and
/// installs the observer and the recorder.
fn begin() -> Log {
    let started = Instant::now();
    let first = !OBSERVING.swap(true, Ordering::SeqCst);
    let active = first
        && crumbkit::events::observe(&UsageLog).installed()
        && context::read()
            .is_some_and(|context| install(&RECORDER, Recorder::new(started, context)));
    Log { active }
}

/// Gives the process's recorder the tool's root `command`, the command line
/// `args` and the tool's `spelling`, as [`Recorder::typed`] describes. The
/// first report, which carries the tool's name, reads the tool's
/// `<TOOL>_USAGE_LOG` variable, and when it turns the log off, the run drops
/// its recorder and reads no other variable (ADR-0280).
pub(super) fn typed(command: &Command, args: &[OsString], spelling: Spelling) {
    drop_when_off(&RECORDER, spelling.tool(), switch::off);
    report(|recorder| recorder.typed(command, args, spelling));
}

/// Drops the recorder in `slot` when it has not heard the tool's name yet
/// and `off` says that the log of `tool` is off. The run's line then counts
/// as written, so no thread writes one.
fn drop_when_off(slot: &Mutex<State>, tool: ToolName, off: impl FnOnce(ToolName) -> bool) {
    if let Some(mut state) = lock(slot)
        && let State::Recording(recorder) = &*state
        && recorder.tool.is_none()
        && off(tool)
    {
        *state = State::Written;
    }
}

/// Applies `change` to the process's recorder, and does nothing without
/// one. The usage log's observer reports through it.
pub(super) fn report(change: impl FnOnce(&mut Recorder)) {
    update(&RECORDER, change);
}

/// Records that the tool ended the run with `exit` after writing
/// `out_bytes` to standard output, and writes the run's line now, as
/// [`crumbkit::events::ended`] describes.
pub(super) fn ended(exit: u8, out_bytes: Option<u64>) {
    report(|recorder| {
        recorder.run.exit = Some(exit);
        recorder.run.out_bytes = out_bytes;
    });
    write(&RECORDER, false);
}

/// Returns the variables that put a child process in this run's trace, as
/// [`crumbkit::trace::child_env`] describes.
pub(super) fn child_env() -> Vec<(&'static str, String)> {
    child_env_in(&RECORDER)
}

/// Returns the trace id and the run's id, or `None` without a recorder.
pub(super) fn ids() -> Option<TraceIds> {
    let state = lock(&RECORDER)?;
    let State::Recording(recorder) = &*state else {
        return None;
    };
    let ids = &recorder.context.ids;
    Some(TraceIds::new(
        ids.trace.as_str().to_owned(),
        ids.run.as_str().to_owned(),
    ))
}

/// Reports whether the signal thread has taken SIGINT, SIGTERM or both, as
/// [`LISTENS`] describes.
pub(super) fn listens() -> bool {
    LISTENS.load(Ordering::SeqCst)
}

impl Recorder {
    /// Returns the recorder of a run that started at `started` in the trace
    /// `context`.
    fn new(started: Instant, context: Context) -> Self {
        Self {
            tool: None,
            version: None,
            started,
            context,
            words: Vec::new(),
            spelling: None,
            tolerated: Vec::new(),
            run: Run::default(),
            signalled: false,
            extensions: Extensions::default(),
            program: None,
        }
    }

    /// Records the name and version of `command`, the tool's root command,
    /// `args`, the command line that `parse` received, whose words after the
    /// program name the line holds as a keyed hash, and `spelling`, in which
    /// the line spells tolerated codes.
    ///
    /// The first call also reads the tool's `<TOOL>_PROGRAM` variable, and
    /// warns on standard error when it holds no program name, so the
    /// warning comes before the tool's output and once per run.
    pub(super) fn typed(&mut self, command: &Command, args: &[OsString], spelling: Spelling) {
        if self.tool.is_none() {
            self.program = caller::program(spelling.tool());
        }
        self.tool = Some(Name::command(command));
        self.version = Name::version(command);
        self.words = args.get(1..).unwrap_or_default().to_vec();
        self.spelling = Some(spelling);
    }

    /// Records a code that the run recovered from, as
    /// [`crumbkit::events::tolerated`] describes. A code that the run already
    /// reported, and every code after the first [`MAX_TOLERATED`], is left
    /// out.
    pub(super) fn tolerated(&mut self, code: Code<'_>) {
        if self.tolerated.len() < MAX_TOLERATED
            && !self.tolerated.iter().any(|held| held.as_code() == code)
        {
            self.tolerated.push(code.to_buf());
        }
    }

    /// Records that `parse` printed help for the command at `path` below
    /// `command`, the long page when `long`, and returned `exit`. A word of
    /// `path` that names no subcommand of `command` is left out.
    pub(super) fn helped(&mut self, command: &Command, path: &[String], long: bool, exit: u8) {
        self.run.command = Name::path(&shape::subcommands(command, path));
        self.run.help = Some(if long { Help::Long } else { Help::Short });
        self.run.exit = Some(exit);
    }

    /// Records the code of a failure or refusal that crumbkit printed, in
    /// `spelling`. The first code of a run stays, so a batch records its
    /// first failure.
    pub(super) fn failed(&mut self, spelling: Spelling, code: Code<'_>) {
        if self.run.code.is_none() {
            self.run.code = Some(Name::code(spelling, code));
        }
    }

    /// Returns the name of the tool, which spells the record's id, from the
    /// spelling that `parse` gives. A run that never reached `parse` has
    /// crumbkit's name, and writes no line.
    fn tool_name(&self) -> ToolName {
        self.spelling.map_or(ToolName::CRUMBKIT, Spelling::tool)
    }

    /// Returns the run's record, as it ended at `now`, with the hashes keyed
    /// with `key`, or `None` when the run never reached `parse`.
    fn finish(
        self,
        key: &[u8; 16],
        now: SystemTime,
        interrupted: bool,
        caller: &Caller,
    ) -> Option<Record> {
        let schema = self.tool_name().schema_id(record::SCHEMA);
        let mut run = self.run;
        if let Some(spelling) = self.spelling {
            run.tolerated = self
                .tolerated
                .iter()
                .map(|code| Name::code(spelling, code.as_code()))
                .collect();
        }
        Some(Record {
            schema,
            tool: self.tool?,
            version: self.version,
            at: super::time::millis(now),
            ms: u64::try_from(self.started.elapsed().as_millis()).unwrap_or(u64::MAX),
            caller: caller.name,
            program: self.program,
            session: Hash::new(key, [caller.session.as_bytes()]),
            args: Hash::new(key, self.words.iter().map(|word| word.as_encoded_bytes())),
            trace: self.context.ids,
            interrupted: interrupted || self.signalled,
            run,
            facts: self.extensions.written(),
        })
    }
}

/// Installs `recorder` in `slot`, and returns whether it did. It installs
/// none when `slot` already had one, or its lock is poisoned.
fn install(slot: &Mutex<State>, recorder: Recorder) -> bool {
    let Some(mut state) = lock(slot) else {
        return false;
    };
    if !matches!(*state, State::Idle) {
        return false;
    }
    *state = State::Recording(recorder);
    true
}

/// Returns the variables that put a child process in the trace of the run
/// in `slot`. It returns none when `slot` has no recorder, or the run has
/// not reached `parse`, because such a run writes no line, and a child must
/// never name a parent that nothing records.
fn child_env_in(slot: &Mutex<State>) -> Vec<(&'static str, String)> {
    match lock(slot).as_deref() {
        Some(State::Recording(recorder)) if recorder.tool.is_some() => recorder.context.child_env(),
        _ => Vec::new(),
    }
}

/// Applies `change` to the recorder in `slot`, and does nothing when there
/// is none.
///
/// `change` can run the tool's own code, such as the closure that
/// [`crate::extend`] passes, while this thread holds the lock. A report that
/// `change` makes in turn would wait for that lock for ever, so while
/// `change` runs, every other use of a recorder's lock on this thread is
/// skipped without a word, as every other usage-log failure is (ADR-0029,
/// ADR-0144). The outer change still applies.
fn update(slot: &Mutex<State>, change: impl FnOnce(&mut Recorder)) {
    if let Some(mut state) = lock(slot)
        && let State::Recording(recorder) = &mut *state
    {
        let changing = Changing::enter();
        let changed = catch_unwind(AssertUnwindSafe(|| change(&mut *recorder)));
        drop(changing);
        if let Err(panic) = changed {
            // The extension that panicked may be half changed, so the run
            // keeps its line without facts. Releasing the lock before the
            // panic goes on keeps it from poisoning the lock, which would
            // cost the run its whole line.
            recorder.extensions.broke();
            drop(state);
            resume_unwind(panic);
        }
    }
}

/// The guard that marks this thread as inside [`update`]'s change, and
/// clears the mark when it drops, even when the change panics.
struct Changing;

impl Changing {
    /// Marks this thread as inside [`update`]'s change.
    fn enter() -> Self {
        CHANGING.set(true);
        Self
    }
}

impl Drop for Changing {
    fn drop(&mut self) {
        CHANGING.set(false);
    }
}

/// Locks `slot`, or returns `None` when its lock is poisoned or this thread
/// is inside [`update`]'s change, which already holds a recorder's lock.
fn lock(slot: &Mutex<State>) -> Option<MutexGuard<'_, State>> {
    if CHANGING.get() {
        return None;
    }
    slot.lock().ok()
}

/// Locks `slot` as [`lock`] does, but waits at most `bound` for another
/// thread to let it go, checking every millisecond. The signal thread locks
/// this way, because the tool's change can hold the lock for as long as it
/// runs.
fn lock_within(slot: &Mutex<State>, bound: Duration) -> Option<MutexGuard<'_, State>> {
    if CHANGING.get() {
        return None;
    }
    let started = Instant::now();
    loop {
        match slot.try_lock() {
            Ok(state) => return Some(state),
            Err(TryLockError::WouldBlock) if started.elapsed() < bound => {
                thread::sleep(Duration::from_millis(1));
            }
            Err(_) => return None,
        }
    }
}

/// Takes the recorder out of the locked `state`, so no other line is
/// written for the run, or returns `None` when there is none. The state
/// then says that the line is being written, until [`written`] marks it
/// written.
fn take(mut state: MutexGuard<'_, State>) -> Option<Recorder> {
    match std::mem::replace(&mut *state, State::Writing) {
        State::Recording(recorder) => Some(recorder),
        other => {
            *state = other;
            None
        }
    }
}

/// Marks the line of the run in `slot` written, after the thread that took
/// the recorder wrote the line or dropped it.
fn written(slot: &Mutex<State>) {
    if let Some(mut state) = lock(slot) {
        *state = State::Written;
    }
}

/// Waits while another thread writes the line of the run in `slot`, for at
/// most `bound`, and returns whether no write is in progress any more. It
/// checks every 5 ms, and a poisoned lock ends the wait.
fn wait_for_line(slot: &Mutex<State>, bound: Duration) -> bool {
    let started = Instant::now();
    loop {
        match lock(slot).as_deref() {
            Some(State::Writing) => {}
            _ => return true,
        }
        if started.elapsed() >= bound {
            return false;
        }
        thread::sleep(Duration::from_millis(5));
    }
}

/// Writes the line of the run in `slot`, once per run. `interrupted` says
/// that a signal ended the run. When another thread is already writing the
/// line, it waits for that write, for at most [`LINE_WAIT`], so neither the
/// end of `main` nor a signal ends the process in the middle of the line.
///
/// The signal thread, which passes `interrupted`, waits at most
/// [`LINE_WAIT`] for the recorder's lock too, and writes no line when the
/// tool's change holds the lock that long, so a slow change never keeps a
/// signal from ending the process.
fn write(slot: &Mutex<State>, interrupted: bool) {
    let state = if interrupted {
        lock_within(slot, LINE_WAIT)
    } else {
        lock(slot)
    };
    let Some(state) = state else {
        return;
    };
    let Some(recorder) = take(state) else {
        let _ = wait_for_line(slot, LINE_WAIT);
        return;
    };
    if let Some(state) = platform::state_home() {
        let now = SystemTime::now();
        // Every failure drops the line without a word (ADR-0029).
        let _ = save(
            &state,
            recorder,
            now,
            interrupted,
            &caller::detect(),
            &LIMITS,
        );
    }
    written(slot);
}

/// Writes the line of `recorder` to `usage.jsonl` in the tool's directory
/// under the `state` directory, or returns `None` when the run never
/// reached `parse` or any step fails.
fn save(
    state: &Path,
    recorder: Recorder,
    now: SystemTime,
    interrupted: bool,
    caller: &Caller,
    limits: &Limits,
) -> Option<()> {
    let dir = state.join(recorder.tool.as_ref()?.as_str());
    file::create_dir(&dir).ok()?;
    let key = key::key(&dir)?;
    let line = record::line(&mut recorder.finish(&key, now, interrupted, caller)?)?;
    file::append(&dir, &line, limits).ok()
}
