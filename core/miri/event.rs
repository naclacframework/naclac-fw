//! Miri tests for `src/event`: the buffers filled through raw pointers.

use crate::event::{with_concat, EventFrame};

#[test]
fn a_frame_filled_in_pieces_reads_back_only_initialised_bytes() {
    let mut frame = EventFrame::<9>::new();
    frame.push(&[1, 2, 3]);
    frame.push_zeros(2);
    frame.push(&[4, 5, 6, 7]);
    assert!(frame.finish() == [1, 2, 3, 0, 0, 4, 5, 6, 7]);
}

#[test]
fn an_empty_frame_reads_back_nothing() {
    let frame = EventFrame::<0>::new();
    assert!(frame.finish().is_empty());
}

#[test]
fn a_join_reads_back_only_the_bytes_the_parts_wrote() {
    let joined = with_concat::<16, _>(&[&[1u8, 2][..], &[][..], &[3u8][..]], |bytes| {
        bytes.to_vec()
    });
    assert!(joined == [1, 2, 3]);
}

#[test]
fn a_join_that_fills_its_buffer_exactly_is_read_in_full() {
    let joined = with_concat::<4, _>(&[&[9u8, 8][..], &[7u8, 6][..]], |bytes| bytes.to_vec());
    assert!(joined == [9, 8, 7, 6]);
}
