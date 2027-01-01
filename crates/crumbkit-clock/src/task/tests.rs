use std::future::Future;
use std::panic::{self, AssertUnwindSafe};
use std::pin::{Pin, pin};
use std::task::{Context, Poll, Waker};
use std::time::Duration;

use super::{remaining, serving};
use crate::Deadline;
use std::time::Instant;

const LIMIT: Duration = Duration::from_secs(20);

/// Polls `work` with a waker that does nothing until it is ready. Every
/// future in these tests wakes itself, so no executor is needed.
fn block_on<F: Future>(work: F) -> F::Output {
    let mut work = pin!(work);
    let mut context = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(output) = work.as_mut().poll(&mut context) {
            return output;
        }
    }
}

/// A future that is pending on its first poll and ready on its second, as
/// a call that waits on a socket is, and that runs `between` in between.
struct YieldOnce<B> {
    between: Option<B>,
}

impl<B: FnOnce() + Unpin> Future for YieldOnce<B> {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<()> {
        match self.between.take() {
            Some(between) => {
                between();
                Poll::Pending
            }
            None => Poll::Ready(()),
        }
    }
}

#[test]
fn a_call_outside_any_request_takes_the_whole_limit() {
    assert_eq!(remaining(LIMIT), LIMIT);
}

#[test]
fn a_call_inside_a_request_takes_what_remains_of_its_deadline() {
    let deadline = Deadline::after(Duration::from_secs(5));
    let left = block_on(serving(deadline, async { remaining(LIMIT) }));
    assert!(left <= Duration::from_secs(5), "{left:?}");
    assert!(left > Duration::from_secs(4), "{left:?}");
}

#[test]
fn a_request_with_more_time_than_the_limit_gives_the_limit() {
    let late = Deadline::after(Duration::from_secs(60));
    assert_eq!(block_on(serving(late, async { remaining(LIMIT) })), LIMIT);
}

#[test]
fn a_call_after_the_deadline_has_no_time() {
    let passed = Deadline::at(Instant::now());
    assert_eq!(
        block_on(serving(passed, async { remaining(LIMIT) })),
        Duration::ZERO
    );
}

#[test]
fn a_request_keeps_its_deadline_after_its_work_waits() {
    let deadline = Deadline::after(Duration::from_secs(5));
    let left = block_on(serving(deadline, async {
        YieldOnce {
            between: Some(|| ()),
        }
        .await;
        remaining(LIMIT)
    }));
    assert!(left <= Duration::from_secs(5), "{left:?}");
}

#[test]
fn the_deadline_does_not_reach_other_work_while_the_request_waits() {
    // Between two polls of the request, the thread runs other work, which
    // must see no request deadline.
    let deadline = Deadline::after(Duration::from_secs(5));
    let mut work = pin!(serving(deadline, async {
        YieldOnce {
            between: Some(|| ()),
        }
        .await;
    }));
    let mut context = Context::from_waker(Waker::noop());
    assert!(work.as_mut().poll(&mut context).is_pending());
    let outside = remaining(LIMIT);
    assert!(work.as_mut().poll(&mut context).is_ready());
    assert_eq!(outside, LIMIT);
}

#[test]
fn a_request_inside_another_keeps_the_earlier_deadline() {
    let soon = Deadline::after(Duration::from_secs(5));
    let late = Deadline::after(Duration::from_secs(60));
    let inner_late = block_on(serving(soon, serving(late, async { remaining(LIMIT) })));
    assert!(inner_late <= Duration::from_secs(5), "{inner_late:?}");
    let inner_soon = block_on(serving(late, serving(soon, async { remaining(LIMIT) })));
    assert!(inner_soon <= Duration::from_secs(5), "{inner_soon:?}");
}

#[test]
fn the_outer_deadline_returns_when_an_inner_request_ends() {
    let soon = Deadline::after(Duration::from_secs(5));
    let late = Deadline::after(Duration::from_secs(15));
    let after_inner = block_on(serving(late, async {
        serving(soon, async {}).await;
        remaining(LIMIT)
    }));
    assert!(after_inner > Duration::from_secs(14), "{after_inner:?}");
    assert!(after_inner <= Duration::from_secs(15), "{after_inner:?}");
}

#[test]
fn a_request_whose_work_panics_leaves_no_deadline_behind() {
    let deadline = Deadline::after(Duration::from_secs(5));
    let caught = panic::catch_unwind(AssertUnwindSafe(|| {
        block_on(serving(deadline, async { panic!("the work failed") }))
    }));
    assert!(caught.is_err());
    assert_eq!(remaining(LIMIT), LIMIT);
}

/// A future that records what `remaining` gives when it is dropped, as a
/// client's cleanup after a cancelled call does.
struct RecordsOnDrop<'a> {
    seen: &'a std::cell::Cell<Option<Duration>>,
}

impl Future for RecordsOnDrop<'_> {
    type Output = ();

    fn poll(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<()> {
        Poll::Pending
    }
}

impl Drop for RecordsOnDrop<'_> {
    fn drop(&mut self) {
        self.seen.set(Some(remaining(LIMIT)));
    }
}

#[test]
fn work_dropped_before_it_ends_still_sees_the_request_deadline() {
    let seen = std::cell::Cell::new(None);
    let deadline = Deadline::after(Duration::from_secs(5));
    let mut work = Box::pin(serving(deadline, RecordsOnDrop { seen: &seen }));
    let mut context = Context::from_waker(Waker::noop());
    assert!(work.as_mut().poll(&mut context).is_pending());
    drop(work);
    let left = seen.get().unwrap();
    assert!(left <= Duration::from_secs(5), "{left:?}");
    assert_eq!(remaining(LIMIT), LIMIT);
}

#[test]
fn a_request_whose_work_can_move_between_threads_can_move_too() {
    fn sendable<T: Send>(_: &T) {}
    let work = serving(Deadline::after(Duration::from_secs(5)), async {
        remaining(LIMIT)
    });
    sendable(&work);
}
