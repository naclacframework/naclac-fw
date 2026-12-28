//! Unit tests for `src/token/unwrap_lamports.rs`: the instruction against the official
//! builder.

use {
    super::*,
    spl_token_2022_interface::{instruction as token_2022, ID as TOKEN_2022_ID},
};

#[test]
fn the_instruction_data_is_what_the_token_program_builds() {
    let key = [1u8; 32].into();
    for amount in [None, Some(0), Some(0x0102_0304_0506_0708), Some(u64::MAX)] {
        let built = token_2022::unwrap_lamports(&TOKEN_2022_ID, &key, &key, &key, &[], amount);
        let (data, len) = unwrap_lamports_data(amount);
        assert!(data[..len] == built.unwrap().data[..]);
    }
}

#[cfg(not(feature = "pinocchio"))]
#[test]
fn the_roles_are_the_account_metas_the_token_program_builds() {
    let key = crate::test_support::key;
    let accounts = [key(1), key(2), key(3)];
    let built = token_2022::unwrap_lamports(
        &TOKEN_2022_ID,
        &accounts[0],
        &accounts[1],
        &accounts[2],
        &[],
        None,
    )
    .unwrap();
    assert!(built.accounts.len() == UNWRAP_LAMPORTS_ROLES.len());
    let expected = accounts.into_iter().zip(UNWRAP_LAMPORTS_ROLES);
    for (meta, (address, role)) in built.accounts.iter().zip(expected) {
        assert!(meta.pubkey == address);
        assert!(role.flags() == (meta.is_signer, meta.is_writable));
    }
}
