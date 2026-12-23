//! Tests of the thread that reads an output pipe.

use std::io::Write;

#[cfg(unix)]
use super::SWEEP;
use super::{CHUNK, Ends, read_through};
use crate::Capture;
use crate::run::output::Keeper;
#[cfg(unix)]
use crate::run::output::OutputCopy;

#[test]
fn the_pipe_reader_leaves_its_chunk_buffer_zeroed_after_the_stream_ends() {
    let (reader, mut writer) = std::io::pipe().unwrap();
    writer.write_all(b"token-4f1d9c").unwrap();
    drop(writer);
    let mut chunk = [0; CHUNK];

    let kept = read_through(
        reader,
        &Ends::default(),
        Keeper::new(&Capture::whole(64).into()),
        None,
        || {},
        &mut chunk,
    )
    .unwrap();

    assert_eq!(kept.captured.bytes(), b"token-4f1d9c");
    assert!(
        chunk.iter().all(|byte| *byte == 0),
        "the chunk buffer kept bytes"
    );
}

/// How long a test waits for a sweep to end before it fails, which only a
/// sweep that waits on its pipe reaches.
#[cfg(unix)]
const HUNG: std::time::Duration = std::time::Duration::from_secs(30);

/// Returns waits that ended before the reader starts, as they have once the
/// drain deadline passes.
#[cfg(unix)]
fn ended() -> Ends {
    let ends = Ends::default();
    ends.set(std::time::Instant::now());
    ends
}

/// Runs `read_through` on `reader` with waits that have ended, on a thread
/// of its own, and returns what it gave, or fails the test when it has not
/// returned after [`HUNG`].
#[cfg(unix)]
fn sweep(
    reader: std::io::PipeReader,
    keeper: Keeper,
    copy: Option<OutputCopy>,
) -> std::io::Result<super::Kept> {
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut chunk = [0; CHUNK];
        let kept = read_through(reader, &ended(), keeper, copy.as_ref(), || {}, &mut chunk);
        let _ = sender.send(kept);
    });
    receiver
        .recv_timeout(HUNG)
        .expect("the sweep waited on its pipe")
}

#[cfg(unix)]
#[test]
fn the_sweep_at_the_drain_deadline_keeps_what_the_pipe_holds_within_the_keepers_limit() {
    let (reader, mut writer) = std::io::pipe().unwrap();
    writer.write_all(&[b'a'; 100]).unwrap();
    let stops = std::sync::atomic::AtomicUsize::new(0);
    let mut chunk = [0; CHUNK];

    // The writer stays open, as a process outside the group holds it.
    let kept = read_through(
        reader,
        &ended(),
        Keeper::new(&Capture::whole(64).into()),
        None,
        || {
            stops.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        },
        &mut chunk,
    )
    .unwrap();

    assert_eq!(kept.captured.bytes(), [b'a'; 64]);
    assert!(kept.captured.over_limit());
    assert_eq!(stops.into_inner(), 1);
    drop(writer);
}

#[cfg(unix)]
#[test]
fn the_sweep_leaves_its_chunk_buffer_zeroed() {
    let (reader, mut writer) = std::io::pipe().unwrap();
    writer.write_all(b"token-4f1d9c").unwrap();
    let mut chunk = [0; CHUNK];

    let kept = read_through(
        reader,
        &ended(),
        Keeper::new(&Capture::whole(64).into()),
        None,
        || {},
        &mut chunk,
    )
    .unwrap();

    assert_eq!(kept.captured.bytes(), b"token-4f1d9c");
    assert!(
        chunk.iter().all(|byte| *byte == 0),
        "the chunk buffer kept bytes"
    );
    drop(writer);
}

#[cfg(unix)]
#[test]
fn the_sweep_stops_calling_a_copy_that_panicked_and_fails_the_reader() {
    let (reader, mut writer) = std::io::pipe().unwrap();
    // Two chunks, which fit a pipe of 16 KiB, the smallest that macOS gives.
    writer.write_all(&vec![b'a'; 2 * CHUNK]).unwrap();
    let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let copy = {
        let calls = std::sync::Arc::clone(&calls);
        OutputCopy::new(move |_| {
            calls.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            panic!("the copy failed");
        })
    };

    let refused = sweep(reader, Keeper::new(&Capture::whole(64).into()), Some(copy));

    assert!(refused.is_err(), "{refused:?}");
    assert_eq!(calls.load(std::sync::atomic::Ordering::Relaxed), 1);
    drop(writer);
}

#[cfg(unix)]
#[test]
fn a_writer_that_never_stops_ends_the_sweep_within_its_cap() {
    let (reader, mut writer) = std::io::pipe().unwrap();
    // The writer fills the pipe whenever it has room, and stops once the
    // reader has closed it.
    let writing = std::thread::spawn(move || while writer.write_all(&[b'a'; CHUNK]).is_ok() {});
    let seen = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let copy = {
        let seen = std::sync::Arc::clone(&seen);
        OutputCopy::new(move |chunk| {
            seen.fetch_add(chunk.len(), std::sync::atomic::Ordering::Relaxed);
        })
    };
    // The sweep starts once the pipe holds bytes.
    let mut fds = [rustix::event::PollFd::new(
        &reader,
        rustix::event::PollFlags::IN,
    )];
    rustix::event::poll(&mut fds, None).unwrap();

    sweep(reader, Keeper::new(&Capture::discard()), Some(copy)).unwrap();

    let seen = seen.load(std::sync::atomic::Ordering::Relaxed);
    assert!(seen > 0, "the sweep read nothing");
    assert!(seen <= SWEEP, "the sweep read {seen} bytes");
    writing.join().unwrap();
}

#[cfg(unix)]
#[test]
fn a_writer_that_holds_the_pipe_open_and_writes_nothing_does_not_hold_the_sweep() {
    let (reader, writer) = std::io::pipe().unwrap();

    let kept = sweep(reader, Keeper::new(&Capture::whole(64).into()), None).unwrap();

    assert_eq!(kept.captured.bytes(), b"");
    assert_eq!(kept.first, None);
    drop(writer);
}
