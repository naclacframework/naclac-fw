//! Unit tests for `src/event/frame.rs`.

use super::*;

#[test]
fn frame_matches_concatenation() {
    let mut frame = EventFrame::<7>::new();
    frame.push(&[1, 2]);
    frame.push(&[3, 4, 5]);
    frame.push_zeros(2);
    assert!(frame.finish() == [1, 2, 3, 4, 5, 0, 0]);
}

#[test]
fn empty_frame_is_complete() {
    let frame = EventFrame::<0>::new();
    assert!(frame.finish().is_empty());
}

#[test]
#[should_panic(expected = "event frame incomplete")]
fn incomplete_frame_panics() {
    let mut frame = EventFrame::<4>::new();
    frame.push(&[1, 2, 3]);
    let _ = frame.finish();
}

#[test]
#[should_panic(expected = "event frame overflow")]
fn overflowing_push_panics() {
    let mut frame = EventFrame::<2>::new();
    frame.push(&[1, 2, 3]);
}
