//! Unit tests for the CPI data buffers.

use super::*;

fn write_pieces(sink: &mut impl ByteSink) {
    sink.push(7);
    sink.extend_from_slice(&[]);
    sink.extend_from_slice(&[1, 2, 3]);
}

#[test]
fn both_buffers_hold_the_pieces_in_order() {
    let mut fixed = FixedBuf::<4>::new();
    write_pieces(&mut fixed);
    assert_eq!(fixed.as_slice(), [7, 1, 2, 3]);

    let mut data = DataBuf::new();
    write_pieces(&mut data);
    assert_eq!(data.as_slice(), [7, 1, 2, 3]);
}

#[test]
#[should_panic]
fn a_fixed_buffer_refuses_a_byte_past_its_end() {
    write_pieces(&mut FixedBuf::<3>::new());
}
