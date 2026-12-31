//! The deadline of the request that an async call serves.
//!
//! A server runs each request's work inside [`serving`], and a client
//! bounds each call that the work makes with [`remaining`], so no call runs
//! past the request that made it. Work outside any request, such as a check
//! before a server listens, has no request deadline, and its calls take
//! their own limit alone.
//!
//! The deadline belongs to the future that [`serving`] returns, and is set
//! for the thread only while that future is polled, as a Tokio task-local
//! value is. Work that the request starts on another task does not inherit
//! it, and takes its own limit. Any executor runs the future, and the
//! module needs no runtime.

use std::cell::Cell;
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;

use crate::Deadline;

#[cfg(test)]
mod tests;

thread_local! {
    /// The deadline of the request whose work this thread is polling, if
    /// any.
    static CURRENT: Cell<Option<Deadline>> = const { Cell::new(None) };
}

/// Runs `work` as the work of a request that must end by `deadline`. Inside
/// another request, the work keeps whichever deadline comes first, so a
/// nested request never gets more time than the one that started it.
pub fn serving<F: Future>(deadline: Deadline, work: F) -> Serving<F> {
    Serving {
        deadline,
        work: Some(Box::pin(work)),
    }
}

/// How long a call may take: what remains of the current request's
/// deadline, at most `limit`, or `limit` outside any request. It is zero
/// once the deadline has passed.
///
/// A client calls it inside its async work, when it sends, because a call
/// made before the work is first polled sees no request. Some APIs read a
/// zero timeout as no limit or refuse it, so a client checks for zero and
/// refuses the call itself before it passes the time on.
#[must_use]
pub fn remaining(limit: Duration) -> Duration {
    CURRENT
        .get()
        .map_or(limit, |deadline| deadline.left().min(limit))
}

/// The future that [`serving`] returns. It polls the work, and drops work
/// that has not ended, with the request's deadline set, and puts back the
/// deadline that was set before, even when the work panics.
#[must_use = "a future does nothing unless it is polled"]
pub struct Serving<F> {
    deadline: Deadline,
    // The work is boxed, so `Serving` is `Unpin` and polls it without
    // unsafe pin projection, which the workspace forbids. It is `None` only
    // inside `drop`, which takes it to drop it with the deadline set.
    work: Option<Pin<Box<F>>>,
}

impl<F> Serving<F> {
    /// Sets the request's deadline, the earlier one inside another request,
    /// and returns the guard that puts the previous one back.
    fn enter(&self) -> Restore {
        let outer = CURRENT.get();
        let deadline = outer.map_or(self.deadline, |outer| outer.earlier(self.deadline));
        CURRENT.set(Some(deadline));
        Restore(outer)
    }
}

impl<F> std::fmt::Debug for Serving<F> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Serving")
            .field("deadline", &self.deadline)
            .finish_non_exhaustive()
    }
}

impl<F: Future> Future for Serving<F> {
    type Output = F::Output;

    fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<F::Output> {
        let _restore = self.enter();
        match self.work.as_mut() {
            Some(work) => work.as_mut().poll(context),
            // The work is taken only by `drop`, after which nothing polls.
            None => Poll::Pending,
        }
    }
}

impl<F> Drop for Serving<F> {
    fn drop(&mut self) {
        let _restore = self.enter();
        drop(self.work.take());
    }
}

/// Puts back the deadline that was set before a poll when the poll ends,
/// by return or by panic.
struct Restore(Option<Deadline>);

impl Drop for Restore {
    fn drop(&mut self) {
        CURRENT.set(self.0);
    }
}
