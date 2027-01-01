//! Unit tests for `src/event/concat.rs`.

use super::*;

#[test]
fn with_concat_joins_parts() {
    let mut out = [0u8; 3];
    let joined = with_concat::<8, _>(&[&[1u8, 2][..], &[3u8][..]], |bytes| {
        out.copy_from_slice(bytes);
        bytes.len()
    });
    assert!(joined == 3 && out == [1, 2, 3]);
}

#[test]
fn with_concat_holds_a_join_of_exactly_n_bytes() {
    let big = [7u8; 1_500];
    let joined = with_concat::<1_503, _>(&[&[1u8, 2][..], &[3u8][..], &big[..]], |bytes| {
        (bytes.len(), bytes[0], bytes[2], bytes[1_502])
    });
    assert!(joined == (1_503, 1, 3, 7));
}

#[test]
#[should_panic(expected = "event too large")]
fn with_concat_panics_when_the_join_exceeds_n() {
    let big = [0u8; 5];
    with_concat::<4, _>(&[&big[..]], |_| ());
}

#[test]
#[should_panic(expected = "event too large")]
fn with_concat_panics_above_the_limit_even_if_the_buffer_has_room() {
    let big = [0u8; STACK_DATA_LEN];
    with_concat::<{ STACK_DATA_LEN + 1 }, _>(&[&[1u8][..], &big[..]], |_| ());
}
