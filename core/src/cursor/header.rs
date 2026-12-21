//! The header word the runtime serializes in front of every non-duplicate account, and the
//! check that a declared field's required flags are present in it.

use super::slots::NON_DUP_MARKER;

/// Non-duplicate little-endian header: `[dup_marker, is_signer, is_writable, executable]`.
#[cfg(feature = "pinocchio")]
pub(super) const HEADER_NOT_DUP: u32 = NON_DUP_MARKER as u32;
#[cfg(feature = "pinocchio")]
pub(super) const HEADER_SIGNER: u32 = 1 << 8;
#[cfg(feature = "pinocchio")]
pub(super) const HEADER_WRITABLE: u32 = 1 << 16;
#[cfg(feature = "pinocchio")]
pub(super) const HEADER_EXECUTABLE: u32 = 1 << 24;

/// Returns `(expected, mask)` such that `header & mask == expected` for non-dup required flags.
pub const fn account_header_check(signer: bool, writable: bool, executable: bool) -> (u32, u32) {
    let mut expected = NON_DUP_MARKER as u32;
    let mut mask = 0xFF;
    if signer {
        expected |= 1 << 8;
        mask |= 0xFF << 8;
    }
    if writable {
        expected |= 1 << 16;
        mask |= 0xFF << 16;
    }
    if executable {
        expected |= 1 << 24;
        mask |= 0xFF << 24;
    }
    (expected, mask)
}

#[cfg(test)]
#[path = "../../tests/unit/cursor/header.rs"]
mod tests;
