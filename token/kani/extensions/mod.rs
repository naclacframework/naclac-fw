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

/// Fails unless `ceil_div_u128` returns the smallest value that covers `numerator`.
fn assert_true_ceiling(numerator: u128, denominator: u128) {
    let Some(result) = ceil_div_u128(numerator, denominator) else {
        panic!("a small division by a non-zero denominator has a result");
    };
    assert!(result * denominator >= numerator);
    assert!(result == 0 || (result - 1) * denominator < numerator);
}

/// `ceil_div_u128` is the exact ceiling for the denominator every fee is divided by.
#[kani::proof]
fn prove_ceil_div_u128_is_true_ceiling_for_basis_points() {
    // Widened from a narrow type, not bounded by `assume`: only then are the high bits constant,
    // without which the solver does not finish.
    let numerator = u128::from(kani::any::<u32>());
    assert_true_ceiling(numerator, 10_000);
}

/// `ceil_div_u128` is the exact ceiling for any small denominator.
#[kani::proof]
fn prove_ceil_div_u128_is_true_ceiling() {
    let numerator = u128::from(kani::any::<u16>());
    let denominator = u128::from(kani::any::<u8>());
    kani::assume(denominator > 0);
    assert_true_ceiling(numerator, denominator);
}

/// A base length that leaves zero to six padding bytes before the account type byte. The padding
/// loop and the TLV loop share one unwind bound, so a mint's 83 bytes are proven separately.
fn any_base_len() -> usize {
    let base_len: usize = kani::any();
    kani::assume((159..=EXTENSION_BASE_OFFSET).contains(&base_len));
    base_len
}

/// `find_extension_bytes` never panics for any padding and TLV bytes.
#[kani::proof]
#[kani::unwind(8)]
fn prove_find_extension_bytes_never_panics() {
    let data: [u8; 182] = kani::any();
    let _ = find_extension_bytes::<TransferFeeAmount>(&data, any_base_len());
}

/// `get_extension` never panics for any padding and TLV bytes.
#[kani::proof]
#[kani::unwind(8)]
fn prove_get_extension_never_panics() {
    let data: [u8; 182] = kani::any();
    let _ = get_extension::<TransferFeeAmount>(&data, any_base_len());
}

/// `first_extension_outside` never panics for any padding and TLV bytes.
#[kani::proof]
#[kani::unwind(8)]
fn prove_first_extension_outside_never_panics() {
    let data: [u8; 182] = kani::any();
    let allowed: [u16; 2] = kani::any();
    let _ = first_extension_outside(&data, any_base_len(), kani::any(), &allowed);
}

/// Neither parser panics on a mint's 83 bytes of padding, and both reject any non-zero one.
#[kani::proof]
#[kani::unwind(90)]
fn prove_mint_padding_must_be_zero() {
    let data: [u8; EXTENSION_BASE_OFFSET + 1] = kani::any();
    let index: usize = kani::any();
    kani::assume((82..EXTENSION_BASE_OFFSET).contains(&index));
    let found = find_extension_bytes::<MintCloseAuthority>(&data, 82);
    let outside = first_extension_outside(&data, 82, 1, &[]);
    if data[index] != 0 {
        assert!(found.is_err());
        assert!(outside.is_err());
    }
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
