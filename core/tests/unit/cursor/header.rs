//! Unit tests for `src/cursor/header.rs`.

use super::account_header_check;

/// Little-endian non-duplicate header `[0xFF, is_signer, is_writable, executable]`.
fn header(signer: bool, writable: bool, executable: bool) -> u32 {
    u32::from_le_bytes([0xFF, signer as u8, writable as u8, executable as u8])
}

#[test]
fn accepts_exactly_the_headers_that_carry_the_required_flags() {
    for req in 0..8u8 {
        let (rs, rw, rx) = (req & 1 != 0, req & 2 != 0, req & 4 != 0);
        let (expected, mask) = account_header_check(rs, rw, rx);
        for have in 0..8u8 {
            let (hs, hw, hx) = (have & 1 != 0, have & 2 != 0, have & 4 != 0);
            let passes = header(hs, hw, hx) & mask == expected;
            let satisfies = (!rs || hs) && (!rw || hw) && (!rx || hx);
            assert!(passes == satisfies);
        }
    }
}

#[test]
fn rejects_every_duplicate_marker() {
    let (expected, mask) = account_header_check(false, false, false);
    for marker in 0..u8::MAX {
        let dup = u32::from_le_bytes([marker, 1, 1, 1]);
        assert!(dup & mask != expected);
    }
}
