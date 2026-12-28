//! Unit tests for `src/token/approve_checked.rs`: the instruction against the official
//! builders.

use {
    super::*,
    spl_token_2022_interface::{instruction as token_2022, ID as TOKEN_2022_ID},
    spl_token_interface::{instruction as classic, ID as CLASSIC_ID},
};

#[test]
fn the_instruction_data_is_what_both_token_programs_build() {
    let source = [1u8; 32].into();
    let mint = [2u8; 32].into();
    let delegate = [3u8; 32].into();
    let owner = [4u8; 32].into();
    let (amount, decimals) = (0x0102_0304_0506_0708u64, 9u8);
    let ours = checked_amount_data(APPROVE_CHECKED, CheckedAmount { amount, decimals });
    let classic_data = classic::approve_checked(
        &CLASSIC_ID,
        &source,
        &mint,
        &delegate,
        &owner,
        &[],
        amount,
        decimals,
    )
    .unwrap()
    .data;
    let token_2022_data = token_2022::approve_checked(
        &TOKEN_2022_ID,
        &source,
        &mint,
        &delegate,
        &owner,
        &[],
        amount,
        decimals,
    )
    .unwrap()
    .data;
    assert!(ours[..] == classic_data[..]);
    assert!(ours[..] == token_2022_data[..]);
}

#[cfg(not(feature = "pinocchio"))]
#[test]
fn the_roles_are_the_account_metas_the_token_program_builds() {
    let key = crate::test_support::key;
    let accounts = [key(1), key(2), key(3), key(4)];
    let built = token_2022::approve_checked(
        &TOKEN_2022_ID,
        &accounts[0],
        &accounts[1],
        &accounts[2],
        &accounts[3],
        &[],
        5,
        6,
    )
    .unwrap();
    assert!(built.accounts.len() == APPROVE_CHECKED_ROLES.len());
    let expected = accounts.into_iter().zip(APPROVE_CHECKED_ROLES);
    for (meta, (address, role)) in built.accounts.iter().zip(expected) {
        assert!(meta.pubkey == address);
        assert!(role.flags() == (meta.is_signer, meta.is_writable));
    }
}
