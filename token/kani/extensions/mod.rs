//! Kani proofs for the TLV parser and byte readers of `src/extensions/mod.rs`.

use super::*;

/// `read_u64` reads the little-endian value at any offset that fits.
#[kani::proof]
fn prove_read_u64_within_contract_never_panics() {
    let bytes: [u8; 16] = kani::any();
    let offset: usize = kani::any();
    // Subtract before comparing so `offset + 8` cannot overflow before `assume`.
    kani::assume(offset <= bytes.len() - 8);
    let value = read_u64(&bytes, offset);
    assert!(value.to_le_bytes() == bytes[offset..offset + 8]);
}

/// `read_u16` reads the little-endian value at any offset that fits.
#[kani::proof]
fn prove_read_u16_within_contract_never_panics() {
    let bytes: [u8; 16] = kani::any();
    let offset: usize = kani::any();
    kani::assume(offset <= bytes.len() - 2);
    let value = read_u16(&bytes, offset);
    assert!(value.to_le_bytes() == bytes[offset..offset + 2]);
}

/// `ceil_div_u128` never panics, returning `None` on zero divisor or overflow.
#[kani::proof]
fn prove_ceil_div_u128_never_panics() {
    let numerator: u128 = kani::any();
    let denominator: u128 = kani::any();
    let _ = ceil_div_u128(numerator, denominator);
}

/// `ceil_div_u128` returns the exact mathematical ceiling when it returns `Some`.
#[kani::proof]
fn prove_ceil_div_u128_is_true_ceiling() {
    let numerator: u128 = kani::any();
    let denominator: u128 = kani::any();
    kani::assume(denominator > 0);
    kani::assume(denominator < 1_000_000);
    kani::assume(numerator < 1_000_000_000);
    if let Some(result) = ceil_div_u128(numerator, denominator) {
        assert!(
            result * denominator >= numerator,
            "result must be large enough to cover numerator"
        );
        if result > 0 {
            assert!(
                (result - 1) * denominator < numerator,
                "result must be the smallest such value, not an overshoot"
            );
        } else {
            assert_eq!(numerator, 0, "result 0 is only correct when numerator is 0");
        }
    }
}

/// `find_extension_bytes` never panics for any token-account bytes (`base_len = 165`).
#[kani::proof]
#[kani::unwind(8)]
fn prove_find_extension_bytes_never_panics_token_account() {
    let data: [u8; 182] = kani::any();
    let _ = find_extension_bytes::<TransferFeeAmount>(&data, 165);
}

/// `find_extension_bytes` never panics for any mint bytes (`base_len = 82`).
#[kani::proof]
#[kani::unwind(90)]
fn prove_find_extension_bytes_never_panics_mint() {
    let data: [u8; 182] = kani::any();
    let _ = find_extension_bytes::<TransferFeeAmount>(&data, 82);
}

/// `get_extension` never panics for any token-account bytes (`base_len = 165`).
#[kani::proof]
#[kani::unwind(8)]
fn prove_get_extension_never_panics_token_account() {
    let data: [u8; 182] = kani::any();
    let _ = get_extension::<TransferFeeAmount>(&data, 165);
}

/// `get_extension` never panics for any mint bytes (`base_len = 82`).
#[kani::proof]
#[kani::unwind(90)]
fn prove_get_extension_never_panics_mint() {
    let data: [u8; 182] = kani::any();
    let _ = get_extension::<TransferFeeAmount>(&data, 82);
}

/// `first_extension_outside` never panics for any token-account bytes.
#[kani::proof]
#[kani::unwind(8)]
fn prove_first_extension_outside_never_panics() {
    let data: [u8; 182] = kani::any();
    let allowed: [u16; 2] = kani::any();
    let _ = first_extension_outside(&data, 165, 2, &allowed);
}

/// What `first_extension_outside` reports is never an allowed type or the end marker.
#[kani::proof]
#[kani::unwind(8)]
fn prove_first_extension_outside_reports_only_disallowed_types() {
    let data: [u8; 182] = kani::any();
    let allowed: [u16; 2] = kani::any();
    if let Ok(Some(entry_type)) = first_extension_outside(&data, 165, 2, &allowed) {
        assert!(entry_type != 0);
        assert!(entry_type != allowed[0] && entry_type != allowed[1]);
    }
}

/// `read_optional_address` never panics when `offset + 32 <= bytes.len()`.
#[kani::proof]
fn prove_read_optional_address_within_contract_never_panics() {
    let bytes: [u8; 64] = kani::any();
    let offset: usize = kani::any();
    kani::assume(offset <= bytes.len() - 32);
    let _ = read_optional_address(&bytes, offset);
}

/// `read_optional_address` returns `None` iff all 32 bytes are zero.
#[kani::proof]
fn prove_read_optional_address_correctness() {
    let bytes: [u8; 32] = kani::any();
    let result = read_optional_address(&bytes, 0);
    if bytes == [0u8; 32] {
        assert!(result.is_none(), "an all-zero window must decode as None");
    } else {
        let got: Option<[u8; 32]> = result.map(|a| a.as_ref().try_into().unwrap());
        assert_eq!(
            got,
            Some(bytes),
            "a non-zero window must decode to exactly those bytes"
        );
    }
}
