//! Unit tests for `src/event/wincode.rs`.

use super::*;

#[test]
fn the_frame_is_the_tag_then_the_discriminator_then_the_wincode_encoding() {
    let mut buffer = [0xEEu8; 32];
    let frame = encode(&0x0102_0304u32, &[7], &[9, 8], &mut buffer).unwrap();
    let encoded = wincode::config::serialize(&0x0102_0304u32, CONFIG).unwrap();
    assert!(frame == [7, 9, 8, 4, 3, 2, 1]);
    assert!(frame[3..] == encoded[..]);
}

#[test]
fn empty_prefixes_leave_only_the_encoding() {
    let mut buffer = [0u8; 16];
    let frame = encode(&0x0102_0304_0506_0708u64, &[], &[], &mut buffer).unwrap();
    assert!(frame == 0x0102_0304_0506_0708u64.to_le_bytes());
}

#[test]
fn a_frame_that_does_not_fit_is_none_and_one_that_just_fits_is_not() {
    assert!(encode(&1u64, &[], &[1, 2], &mut [0u8; 9]).is_none());
    assert!(encode(&1u64, &[], &[1, 2], &mut [0u8; 10]).is_some());
    assert!(encode(&1u64, &[3], &[1, 2], &mut [0u8; 10]).is_none());
    assert!(encode(&1u64, &[], &[1, 2, 3], &mut [0u8; 2]).is_none());
}

#[test]
fn only_fixed_size_types_are_framed_on_the_stack() {
    const {
        assert!(Framing::<u64>::ON_STACK);
        assert!(Framing::<[u8; 32]>::ON_STACK);
        assert!(!Framing::<crate::prelude::Vec<u8>>::ON_STACK);
        assert!(!Framing::<[u8; MAX_FRAME_BYTES]>::ON_STACK);
    }
}

#[test]
fn both_framings_produce_the_same_bytes() {
    let mut seen = None;
    with_frame(&[1], &[2, 3], &0xAABB_CCDDu32, |frame| {
        seen = Some(frame.to_vec())
    });
    assert!(seen.unwrap() == [1, 2, 3, 0xDD, 0xCC, 0xBB, 0xAA]);

    let mut seen = None;
    with_frame(
        &[1],
        &[2, 3],
        &crate::prelude::Vec::from([5u8, 6]),
        |frame| seen = Some(frame.to_vec()),
    );
    assert!(seen.unwrap() == [1, 2, 3, 2, 0, 0, 0, 5, 6]);
}
