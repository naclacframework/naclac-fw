//! Unit tests for `src/extensions/reallocate.rs`: the hand-encoded instruction against the
//! official builder.

use {
    super::*,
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
        let (account, payer, owner) = ([1; 32].into(), [2; 32].into(), [3; 32].into());
        let official = official_reallocate(&TOKEN_2022_ID, &account, &payer, &owner, &[], &theirs)
            .unwrap()
            .data;
        let Ok((data, len)) = reallocate_data(&ours) else {
            panic!("up to four types fit");
        };
        assert!(data[..len] == official[..]);
    }
}

#[test]
fn more_types_than_exist_are_refused() {
    let types = [AccountExtensionType::MemoTransfer; 5];
    assert!(reallocate_data(&types) == Err(NaclacError::InvalidInstructionData.into()));
}
