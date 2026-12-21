//! Unit tests for `src/cpi/data_buffer.rs`.

use super::CpiDataBuffer;

#[test]
fn writes_up_to_capacity_in_order() {
    let mut buf = CpiDataBuffer::<5>::new();
    buf.extend_from_slice(&[1, 2]);
    buf.push(3);
    buf.extend_from_slice(&[4, 5]);
    assert!(buf.bytes().ok() == Some(&[1u8, 2, 3, 4, 5][..]));
}

#[test]
fn a_write_past_capacity_fails_instead_of_truncating() {
    let mut buf = CpiDataBuffer::<4>::new();
    buf.extend_from_slice(&[1, 2, 3]);
    buf.extend_from_slice(&[4, 5]);
    assert!(buf.bytes().is_err());
    buf.push(6);
    assert!(buf.bytes().is_err());
}

#[test]
fn nothing_written_is_empty() {
    let buf = CpiDataBuffer::<0>::new();
    assert!(buf.bytes().ok() == Some(&[][..]));
}
