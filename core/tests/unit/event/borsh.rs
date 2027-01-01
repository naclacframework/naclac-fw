//! Unit tests for `src/event/borsh.rs`.

use {super::*, crate::prelude::Vec};

#[test]
fn the_frame_is_the_tag_then_the_discriminator_then_the_borsh_encoding() {
    let seen = with_frame::<32, _, _>(&[7], &[9, 8], &0x0102_0304u32, |frame| frame.to_vec());
    assert!(seen == [7, 9, 8, 4, 3, 2, 1]);
}

#[test]
fn a_frame_is_the_same_in_its_callers_stack_frame_and_in_its_own() {
    let value = Vec::from([5u8, 6]);
    let inline = with_frame::<9, _, _>(&[1], &[2, 3], &value, |frame| frame.to_vec());
    let own = with_frame::<STACK_DATA_LEN, _, _>(&[1], &[2, 3], &value, |frame| frame.to_vec());
    assert!(inline == [1, 2, 3, 2, 0, 0, 0, 5, 6]);
    assert!(own == inline);
}

#[test]
#[should_panic(expected = "event is longer than 3072 bytes")]
fn a_frame_above_its_room_in_the_callers_stack_frame_panics() {
    with_frame::<8, _, _>(&[1], &[2, 3], &Vec::from([5u8, 6]), |_| ());
}

#[test]
#[should_panic(expected = "event is longer than 3072 bytes")]
fn an_event_above_the_limit_panics() {
    let value = Vec::from([0u8; STACK_DATA_LEN]);
    with_frame::<STACK_DATA_LEN, _, _>(&[], &[1], &value, |_| ());
}

#[test]
fn a_fixed_size_type_reserves_its_size_and_a_prefix() {
    const {
        assert!(fixed_frame_len::<u64>() == 8 + MAX_PREFIX_BYTES);
        assert!(fixed_frame_len::<[u8; 32]>() == 32 + MAX_PREFIX_BYTES);
        assert!(fixed_frame_len::<[u8; STACK_DATA_LEN]>() == STACK_DATA_LEN);
    }
}
