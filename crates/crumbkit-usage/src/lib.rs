//! [`start`]: crate::start()
//! [`start_under`]: crate::start_under()
//! [`Log`]: crate::Log
//! [`Facts`]: crate::Facts
//! [`Key`]: crate::Key
//! [`Label`]: crate::Label
//! [`Extension`]: crate::Extension
//! [`extend`]: crate::extend()
//! [`lock_waited`]: crate::lock_waited()
//! [`context`]: crate::context()
//! [`log_path`]: crate::log_path()
#![doc = include_str!("../README.md")]
#![cfg_attr(test, allow(clippy::disallowed_methods, reason = "test code"))]

mod caller;
mod context;
mod facts;
mod fields;
mod file;
mod key;
mod observer;
mod platform;
mod program;
mod record;
mod recorder;
mod shape;
mod switch;
#[cfg(test)]
mod testing;
mod time;

pub use self::facts::{Extension, Facts, Key, Label, extend};
pub use self::fields::{context, lock_waited};
pub use self::file::log_path;
pub use self::recorder::{Log, start, start_under};

#[cfg(not(any(unix, windows)))]
compile_error!("crumbkit-usage builds only on Unix and Windows");
