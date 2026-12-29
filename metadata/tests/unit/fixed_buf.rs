//! Unit tests for the CPI data buffers.

use super::*;

#[test]
fn data_buf_keeps_bytes_on_the_stack_up_to_its_room() {
    let mut data = DataBuf::new();
    data.push(7);
    data.extend_from_slice(&[1u8; STACK_DATA_LEN - 1]);
    assert!(data.heap.is_empty());
    assert_eq!(data.as_slice().len(), STACK_DATA_LEN);
    assert_eq!(data.as_slice()[0], 7);
    assert_eq!(data.as_slice()[STACK_DATA_LEN - 1], 1);
}

#[test]
fn data_buf_moves_every_byte_to_the_heap_above_its_room() {
    let mut data = DataBuf::new();
    data.push(7);
    data.extend_from_slice(&[1u8; STACK_DATA_LEN]);
    data.push(9);
    let mut expected = [1u8; STACK_DATA_LEN + 2];
    expected[0] = 7;
    expected[STACK_DATA_LEN + 1] = 9;
    assert_eq!(data.as_slice(), &expected[..]);
}
