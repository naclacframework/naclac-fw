//! Unit tests for `src/extensions/reallocate.rs`: the hand-encoded instruction against the
//! official builder.

use {
    super::*,
    crate::test_support::key,
    alloc::vec::Vec,
    spl_token_2022_interface::{
        extension::ExtensionType, instruction::reallocate as official_reallocate,
        ID as TOKEN_2022_ID,
    },
};

const TYPES: [(AccountExtensionType, ExtensionType); 4] = [
    (
        AccountExtensionType::ConfidentialTransferAccount,
        ExtensionType::ConfidentialTransferAccount,
    ),
    (
        AccountExtensionType::MemoTransfer,
        ExtensionType::MemoTransfer,
    ),
    (AccountExtensionType::CpiGuard, ExtensionType::CpiGuard),
    (
        AccountExtensionType::ConfidentialTransferFeeAmount,
        ExtensionType::ConfidentialTransferFeeAmount,
    ),
];

#[test]
fn the_data_is_what_token_2022_builds() {
    for count in 0..=TYPES.len() {
        let ours: Vec<AccountExtensionType> = TYPES[..count].iter().map(|pair| pair.0).collect();
        let theirs: Vec<ExtensionType> = TYPES[..count].iter().map(|pair| pair.1).collect();
        let official = official_reallocate(
            &TOKEN_2022_ID,
            &key(1),
            &key(2),
            &key(3),
            &[],
            &theirs,
        )
        .unwrap()
        .data;
        let Ok((data, len)) = instruction_data(&ours) else {
            panic!("up to four types fit");
        };
        assert!(data[..len] == official[..]);
    }
}

#[test]
fn more_types_than_exist_are_refused() {
    let types = [AccountExtensionType::MemoTransfer; 5];
    assert!(instruction_data(&types) == Err(NaclacError::InvalidInstructionData.into()));
}
