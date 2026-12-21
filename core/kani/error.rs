//! Kani proofs for `src/error.rs`.

use super::*;

/// `to_code` never panics and stays inside `naclac-client`'s framework error range.
#[kani::proof]
fn prove_to_code_is_total_and_in_decoder_range() {
    let index: usize = kani::any();
    let error: NaclacError = if kani::any() {
        NaclacError::ConstraintMut
    } else {
        NaclacError::TooManyAccountEntries
    };
    let code = error.to_code(index);
    let clamped = if index > MAX_ERROR_ACCOUNT_INDEX {
        MAX_ERROR_ACCOUNT_INDEX
    } else {
        index
    };
    assert_eq!(code, 10_000 + (clamped as u32) * 100 + (error as u32));
    assert!(code >= FRAMEWORK_ERROR_BASE && code < FRAMEWORK_ERROR_BASE + 256 * 100);
}
