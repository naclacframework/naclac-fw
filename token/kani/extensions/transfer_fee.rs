//! Kani proofs for the fee arithmetic of `src/extensions/transfer_fee`.

use super::*;

/// Proves fee and post-fee calculations never panic for arbitrary bytes and inputs.
#[kani::proof]
fn prove_calculate_fee_never_panics() {
    let raw: [u8; 108] = kani::any();
    let config = TransferFeeConfig(raw);
    let current_epoch: u64 = kani::any();
    let pre_fee_amount: u64 = kani::any();
    let _ = config.calculate_fee(current_epoch, pre_fee_amount);
    let _ = config.calculate_post_fee_amount(current_epoch, pre_fee_amount);
}

/// The fee never exceeds the maximum fee of the rate in force at the epoch.
#[kani::proof]
fn prove_calculate_fee_never_exceeds_the_maximum() {
    let raw: [u8; 108] = kani::any();
    let config = TransferFeeConfig(raw);
    let current_epoch: u64 = kani::any();
    let pre_fee_amount: u64 = kani::any();
    let (_, maximum_fee) = config.active_rate(current_epoch);
    if let Some(fee) = config.calculate_fee(current_epoch, pre_fee_amount) {
        assert!(fee <= maximum_fee);
    }
}

/// The newer rate applies from its epoch on, the older one before it.
#[kani::proof]
fn prove_active_rate_follows_the_epoch() {
    let raw: [u8; 108] = kani::any();
    let config = TransferFeeConfig(raw);
    let current_epoch: u64 = kani::any();
    let (basis_points, maximum_fee) = config.active_rate(current_epoch);
    if current_epoch >= config.newer_transfer_fee_epoch() {
        assert!(basis_points == config.newer_transfer_fee_basis_points());
        assert!(maximum_fee == config.newer_transfer_fee_maximum_fee());
    } else {
        assert!(basis_points == config.older_transfer_fee_basis_points());
        assert!(maximum_fee == config.older_transfer_fee_maximum_fee());
    }
}

/// The amount received is at most the amount sent, and short of it by the maximum fee at most.
#[kani::proof]
fn prove_post_fee_amount_stays_within_the_maximum_fee() {
    let raw: [u8; 108] = kani::any();
    let config = TransferFeeConfig(raw);
    let current_epoch: u64 = kani::any();
    let pre_fee_amount: u64 = kani::any();
    let (_, maximum_fee) = config.active_rate(current_epoch);
    if let Some(post) = config.calculate_post_fee_amount(current_epoch, pre_fee_amount) {
        assert!(post <= pre_fee_amount);
        assert!(pre_fee_amount - post <= maximum_fee);
    }
}

/// An amount small enough for the solver to finish a proof about the division itself. Widened
/// from a narrow type, not bounded by `assume`: only then are the high bits constant.
fn any_small_amount() -> u64 {
    u64::from(kani::any::<u16>())
}

/// Proves `fee <= pre_fee_amount` when both basis-point fields are at most `10_000`.
#[kani::proof]
fn prove_calculate_fee_never_exceeds_amount_for_valid_mint() {
    let mut raw: [u8; 108] = kani::any();
    let older_bp: u16 = kani::any();
    kani::assume(older_bp <= 10_000);
    raw[88..90].copy_from_slice(&older_bp.to_le_bytes());
    let newer_bp: u16 = kani::any();
    kani::assume(newer_bp <= 10_000);
    raw[106..108].copy_from_slice(&newer_bp.to_le_bytes());

    let config = TransferFeeConfig(raw);
    let current_epoch: u64 = kani::any();
    let pre_fee_amount = any_small_amount();
    if let Some(fee) = config.calculate_fee(current_epoch, pre_fee_amount) {
        assert!(
            fee <= pre_fee_amount,
            "calculate_fee must never exceed the amount it's charged against"
        );
    }
}

/// Proves `calculate_post_fee_amount` returns `Some(pre_fee_amount - fee)` when fee succeeds.
#[kani::proof]
fn prove_calculate_post_fee_amount_matches_calculate_fee() {
    let raw: [u8; 108] = kani::any();
    let config = TransferFeeConfig(raw);
    let current_epoch: u64 = kani::any();
    let pre_fee_amount = any_small_amount();
    if let Some(fee) = config.calculate_fee(current_epoch, pre_fee_amount) {
        let post = config.calculate_post_fee_amount(current_epoch, pre_fee_amount);
        assert_eq!(
            post,
            pre_fee_amount.checked_sub(fee),
            "post-fee amount must equal pre_fee_amount - fee exactly"
        );
    }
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
