//! Tests of the thread that reads an output pipe.

use std::io::Write;

use super::{CHUNK, Ends, read_through};
use crate::Capture;
use crate::run::output::Keeper;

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
