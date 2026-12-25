//! Unit tests for `src/extensions/transfer_fee.rs`: the fee arithmetic against the official
//! `TransferFeeConfig`.

use {super::*, spl_token_2022_interface::extension::transfer_fee as official};

const NEWER_EPOCH: u64 = 10;
const EPOCHS: [u64; 5] = [0, 9, 10, 11, u64::MAX];
const AMOUNTS: [u64; 8] = [0, 1, 2, 99, 10_000, 10_001, u64::MAX / 2, u64::MAX];
const BASIS_POINTS: [u16; 6] = [0, 1, 100, 9_999, 10_000, u16::MAX];
const MAXIMUM_FEES: [u64; 4] = [0, 1, 5_000, u64::MAX];

/// The bytes of a config whose older rate is `older` and whose rate from `NEWER_EPOCH` on is
/// `newer`, each as `(basis points, maximum fee)`.
fn config_bytes(older: (u16, u64), newer: (u16, u64)) -> [u8; 108] {
    let mut data = [0u8; 108];
    data[80..88].copy_from_slice(&older.1.to_le_bytes());
    data[88..90].copy_from_slice(&older.0.to_le_bytes());
    data[90..98].copy_from_slice(&NEWER_EPOCH.to_le_bytes());
    data[98..106].copy_from_slice(&newer.1.to_le_bytes());
    data[106..108].copy_from_slice(&newer.0.to_le_bytes());
    data
}

fn assert_same_fees(data: [u8; 108]) {
    let ours = TransferFeeConfig(data);
    let theirs: official::TransferFeeConfig = bytemuck::pod_read_unaligned(&data);
    for epoch in EPOCHS {
        for amount in AMOUNTS {
            let fee = theirs.calculate_epoch_fee(epoch, amount);
            assert!(ours.calculate_fee(epoch, amount) == fee);
            let post = fee.and_then(|fee| amount.checked_sub(fee));
            assert!(ours.calculate_post_fee_amount(epoch, amount) == post);
        }
    }
}

#[test]
fn fees_match_the_official_calculation_at_every_rate_and_cap() {
    for points in BASIS_POINTS {
        for maximum in MAXIMUM_FEES {
            assert_same_fees(config_bytes((points, maximum), (50, 7)));
            assert_same_fees(config_bytes((50, 7), (points, maximum)));
        }
    }
}

#[test]
fn the_newer_rate_applies_from_its_epoch_on() {
    let config = TransferFeeConfig(config_bytes((100, u64::MAX), (200, u64::MAX)));
    assert!(config.calculate_fee(NEWER_EPOCH - 1, 10_000) == Some(100));
    assert!(config.calculate_fee(NEWER_EPOCH, 10_000) == Some(200));
    assert!(config.calculate_post_fee_amount(NEWER_EPOCH, 10_000) == Some(9_800));
}

#[test]
fn a_fee_is_rounded_up_and_capped() {
    let config = TransferFeeConfig(config_bytes((1, 3), (1, 3)));
    assert!(config.calculate_fee(0, 1) == Some(1));
    assert!(config.calculate_fee(0, 1_000_000) == Some(3));
}
