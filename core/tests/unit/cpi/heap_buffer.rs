//! Unit tests for `src/cpi/heap_buffer.rs`.

use super::CpiHeapBuffer;

#[test]
fn exactly_filled_returns_the_bytes() {
    let mut buf = CpiHeapBuffer::with_len(4).ok().unwrap();
    buf.push(1);
    buf.extend_from_slice(&[2, 3]);
    buf.push(4);
    assert!(buf.bytes().ok() == Some(&[1u8, 2, 3, 4][..]));
}

#[test]
fn a_short_payload_is_never_returned() {
    let mut buf = CpiHeapBuffer::with_len(4).ok().unwrap();
    buf.extend_from_slice(&[1, 2, 3]);
    assert!(buf.bytes().is_err());
}

#[test]
fn an_overflowing_payload_is_never_returned() {
    let mut buf = CpiHeapBuffer::with_len(2).ok().unwrap();
    buf.extend_from_slice(&[1, 2, 3]);
    assert!(buf.bytes().is_err());
}

#[test]
fn fill_rest_counts_the_remainder_as_written() {
    let mut buf = CpiHeapBuffer::with_len(3).ok().unwrap();
    buf.push(9);
    let filled = buf.fill_rest(|rest| {
        for (i, b) in rest.iter_mut().enumerate() {
            *b = i as u8 + 1;
        }
        Ok(())
    });
    assert!(filled.is_ok());
    assert!(buf.bytes().ok() == Some(&[9u8, 1, 2][..]));
}

#[test]
fn an_empty_payload_needs_no_allocation() {
    let buf = CpiHeapBuffer::with_len(0).ok().unwrap();
    assert!(buf.bytes().ok() == Some(&[][..]));
}
