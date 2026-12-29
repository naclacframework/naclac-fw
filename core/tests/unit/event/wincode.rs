//! Unit tests for `src/event/wincode.rs`.

use {super::*, crate::cpi::STACK_DATA_LEN};

#[test]
fn the_frame_is_the_tag_then_the_discriminator_then_the_wincode_encoding() {
    let mut seen = None;
    with_frame::<32, _, _>(&[7], &[9, 8], &0x0102_0304u32, |frame| {
        seen = Some(frame.to_vec())
    });
    assert!(seen.unwrap() == [7, 9, 8, 4, 3, 2, 1]);
}

#[test]
fn a_fixed_size_type_reserves_its_size_and_a_prefix() {
    const {
        assert!(frame_len::<u64>() == 8 + MAX_PREFIX_BYTES);
        assert!(frame_len::<[u8; 32]>() == 32 + MAX_PREFIX_BYTES);
        assert!(frame_len::<crate::prelude::Vec<u8>>() == STACK_DATA_LEN);
        assert!(frame_len::<[u8; STACK_DATA_LEN]>() == STACK_DATA_LEN);
    }
}

#[test]
fn a_frame_above_the_reserved_length_is_built_whole() {
    let mut seen = None;
    with_frame::<4, _, _>(
        &[1],
        &[2, 3],
        &crate::prelude::Vec::from([5u8, 6]),
        |frame| seen = Some(frame.to_vec()),
    );
    assert!(seen.unwrap() == [1, 2, 3, 2, 0, 0, 0, 5, 6]);
}
