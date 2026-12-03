//! Reading what a tool printed on standard output and how it exited, for a
//! caller that runs the tool itself.

use std::{fmt, io};

use serde::de::DeserializeOwned;

use crate::envelope::{Answer, Data, Envelope, Slots, read_failure_slots, sealed::Sealed};
use crate::failure::Failure;
use crate::{SchemaId, ToolId};

#[cfg(test)]
mod tests;

/// How a tool's process ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exit {
    /// It exited with this code.
    Code(i32),
    /// This signal, by its number, ended it.
    Signal(i32),
}

/// A document that a tool printed, with the code it exited with.
#[derive(Clone, Debug, PartialEq)]
pub struct Answered<D: Data> {
    /// The document.
    pub envelope: Envelope<D>,
    /// The exit code: 0, 1 when rows report a problem, or another code
    /// when a batch or a prose result lists failures.
    pub exit: i32,
}

/// Why a tool's answer is not the document the caller expects.
#[derive(Debug)]
pub enum ToolError {
    /// The program could not be started.
    Start(io::Error),
    /// The run could not follow the program to its end.
    Lost(io::Error),
    /// The deadline passed, and the run stopped the program.
    TimedOut,
    /// The run's cancel was cancelled, and the run stopped the program.
    Cancelled,
    /// Standard output passed `limit` bytes, and the run stopped the
    /// program.
    OverLimit {
        /// The limit in bytes.
        limit: usize,
    },
    /// A signal ended the program.
    Signalled {
        /// The signal's number.
        signal: i32,
        /// The last bytes of standard error.
        stderr_tail: Vec<u8>,
    },
    /// The tool printed its failure document and exited with `status`.
    Failed {
        /// The exit code, which is not 0.
        status: i32,
        /// The failure.
        failure: Box<Failure>,
        /// The last bytes of standard error.
        stderr_tail: Vec<u8>,
    },
    /// Standard output holds no document the caller can read.
    Unreadable {
        /// How the program ended.
        exit: Exit,
        /// Why the output does not read.
        why: Unreadable,
        /// The last bytes of standard error.
        stderr_tail: Vec<u8>,
    },
}

impl fmt::Display for ToolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Start(error) => write!(f, "the tool cannot start: {error}"),
            Self::Lost(error) => write!(f, "the run cannot follow the tool to its end: {error}"),
            Self::TimedOut => f.write_str("the tool did not finish before its deadline"),
            Self::Cancelled => f.write_str("the run of the tool was cancelled"),
            Self::OverLimit { limit } => {
                write!(
                    f,
                    "the tool printed more than {limit} bytes on standard output"
                )
            }
            Self::Signalled { signal, .. } => write!(f, "signal {signal} ended the tool"),
            Self::Failed {
                status, failure, ..
            } => write!(
                f,
                "the tool failed with exit {status}: {} ({})",
                failure.message, failure.code
            ),
            Self::Unreadable { why, .. } => write!(f, "the tool's output does not read: {why}"),
        }
    }
}

impl std::error::Error for ToolError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Start(error) | Self::Lost(error) => Some(error),
            Self::Unreadable { why, .. } => Some(why),
            _ => None,
        }
    }
}

/// Why standard output holds no document the caller can read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unreadable {
    /// Standard output is empty or holds only white space.
    Empty,
    /// Standard output is not JSON.
    NotJson,
    /// The document has no `schema`, or it is `null` or not a string, or
    /// the JSON is not an object.
    NoSchema,
    /// The document names another id than the caller expects, such as
    /// another tool's failure document or another version.
    WrongSchema {
        /// The id the document names.
        found: String,
        /// The id the caller expects.
        expected: SchemaId,
    },
    /// The document names the expected id and does not read as it.
    Malformed {
        /// The id the document names.
        id: String,
        /// Why it does not read.
        error: String,
    },
    /// The exit code does not fit the document: a failure document with
    /// exit 0, or a document with an exit other than 0 or 1 and no
    /// failures listed.
    StatusDisagrees {
        /// The id the document names.
        id: String,
        /// The exit code.
        status: i32,
    },
}

impl fmt::Display for Unreadable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("standard output is empty"),
            Self::NotJson => f.write_str("standard output is not JSON"),
            Self::NoSchema => f.write_str("the document has no string `schema`"),
            Self::WrongSchema { found, expected } => {
                write!(f, "the document is {found}, not {expected}")
            }
            Self::Malformed { id, error } => write!(f, "the {id} document does not read: {error}"),
            Self::StatusDisagrees { id, status } => {
                write!(f, "the {id} document does not fit exit {status}")
            }
        }
    }
}

impl std::error::Error for Unreadable {}

/// The id that [`read_bare`] names in an error, because a document with no
/// envelope names no id.
const BARE: &str = "(no envelope)";

/// Reads a tool's standard output as `D`'s document or the tool's failure
/// document, given how the tool exited.
///
/// - A signal gives [`ToolError::Signalled`].
/// - The failure document with a non-zero exit gives [`ToolError::Failed`],
///   and with exit 0 [`Unreadable::StatusDisagrees`].
/// - `D`'s document reads with exit 0, with exit 1, which crumbkit gives
///   when rows report a problem, and with any other exit when the shape is
///   [`Batch`](crate::Batch) or [`Prose`](crate::Prose) and `failures` is
///   not empty. [`Answered::exit`] keeps the code, so a caller can apply a
///   stricter rule.
/// - Anything else gives [`ToolError::Unreadable`].
///
/// Standard error is never parsed; its tail goes into the error for a
/// person to read.
///
/// # Errors
///
/// Returns a [`ToolError`] as listed above.
pub fn read<D: Data>(
    exit: Exit,
    stdout: &[u8],
    stderr_tail: &[u8],
) -> Result<Answered<D>, ToolError> {
    let status = match exit {
        Exit::Signal(signal) => {
            return Err(ToolError::Signalled {
                signal,
                stderr_tail: stderr_tail.to_vec(),
            });
        }
        Exit::Code(status) => status,
    };
    let unreadable = |why| ToolError::Unreadable {
        exit,
        why,
        stderr_tail: stderr_tail.to_vec(),
    };
    match Answer::<D>::from_slice(stdout).map_err(unreadable)? {
        Answer::Failure(failure) => failed(D::SCHEMA.tool(), status, failure, exit, stderr_tail),
        Answer::Document(envelope) => {
            let lists_failures = envelope
                .extras
                .failures()
                .is_some_and(|failures| !failures.is_empty());
            if status == 0 || status == 1 || lists_failures {
                Ok(Answered {
                    envelope,
                    exit: status,
                })
            } else {
                Err(unreadable(Unreadable::StatusDisagrees {
                    id: D::SCHEMA.to_string(),
                    status,
                }))
            }
        }
    }
}

/// Reads a tool's standard output as the tool's failure document, for a
/// caller that has no [`Data`] type for the command's document.
///
/// Returns `Ok(Some(failure))` for the failure document with a non-zero
/// exit, and `Ok(None)` when standard output is a JSON object whose string
/// `schema` names another document, which the caller then reads itself.
///
/// # Errors
///
/// Returns [`ToolError::Signalled`] for a signal, and
/// [`ToolError::Unreadable`] when standard output is empty, is not JSON, has
/// no string `schema`, or is a failure document that does not read or comes
/// with exit 0.
pub fn read_failure(
    tool: ToolId,
    exit: Exit,
    stdout: &[u8],
    stderr_tail: &[u8],
) -> Result<Option<Box<Failure>>, ToolError> {
    let status = match exit {
        Exit::Signal(signal) => {
            return Err(ToolError::Signalled {
                signal,
                stderr_tail: stderr_tail.to_vec(),
            });
        }
        Exit::Code(status) => status,
    };
    let unreadable = |why| ToolError::Unreadable {
        exit,
        why,
        stderr_tail: stderr_tail.to_vec(),
    };
    let slots = Slots::from_slice(stdout).map_err(unreadable)?;
    let Some(schema) = slots.schema() else {
        return Err(unreadable(Unreadable::NoSchema));
    };
    if schema != tool.failure_id() {
        return Ok(None);
    }
    let failure = read_failure_slots(schema, &slots).map_err(unreadable)?;
    if status == 0 {
        return Err(unreadable(Unreadable::StatusDisagrees {
            id: schema.to_owned(),
            status,
        }));
    }
    Ok(Some(failure))
}

/// Reads a document that a tool printed without crumbkit's envelope, as
/// `crumbkit::Envelope::Without` prints a single result, straight into `D`.
///
/// The tool's failure document on standard output still gives
/// [`ToolError::Failed`]. A batch printed without its envelope prints its
/// failures as text on standard error, which this crate does not read, so
/// such a batch that exits other than 0 or 1 gives
/// [`Unreadable::StatusDisagrees`] with standard error's tail in the error.
///
/// # Errors
///
/// Returns a [`ToolError`] for a signal, the failure document, an exit
/// other than 0 or 1, and output that is empty, is not JSON or does not
/// read as `D`.
pub fn read_bare<D: DeserializeOwned>(
    tool: ToolId,
    exit: Exit,
    stdout: &[u8],
    stderr_tail: &[u8],
) -> Result<D, ToolError> {
    let status = match exit {
        Exit::Signal(signal) => {
            return Err(ToolError::Signalled {
                signal,
                stderr_tail: stderr_tail.to_vec(),
            });
        }
        Exit::Code(status) => status,
    };
    let unreadable = |why| ToolError::Unreadable {
        exit,
        why,
        stderr_tail: stderr_tail.to_vec(),
    };
    match Slots::from_slice(stdout) {
        Err(Unreadable::NoSchema) => {}
        Err(why) => return Err(unreadable(why)),
        Ok(slots) => {
            if slots.schema() == Some(tool.failure_id().as_str()) {
                let failure = read_failure_slots(&tool.failure_id(), &slots).map_err(unreadable)?;
                return failed(tool, status, failure, exit, stderr_tail);
            }
        }
    }
    if status != 0 && status != 1 {
        return Err(unreadable(Unreadable::StatusDisagrees {
            id: BARE.to_owned(),
            status,
        }));
    }
    serde_json::from_slice(stdout).map_err(|error| {
        unreadable(Unreadable::Malformed {
            id: BARE.to_owned(),
            error: error.to_string(),
        })
    })
}

/// Returns the error for `tool`'s failure document with exit `status`.
fn failed<T>(
    tool: ToolId,
    status: i32,
    failure: Box<Failure>,
    exit: Exit,
    stderr_tail: &[u8],
) -> Result<T, ToolError> {
    if status == 0 {
        return Err(ToolError::Unreadable {
            exit,
            why: Unreadable::StatusDisagrees {
                id: tool.failure_id(),
                status,
            },
            stderr_tail: stderr_tail.to_vec(),
        });
    }
    Err(ToolError::Failed {
        status,
        failure,
        stderr_tail: stderr_tail.to_vec(),
    })
}
