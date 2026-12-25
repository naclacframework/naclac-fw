//! Unit tests for `src/token/invoke.rs`: the discriminators, the amount encoding and the account
//! roles against the official builders.

use {
    super::*,
    spl_token_2022_interface::{instruction as token_2022, ID as TOKEN_2022_ID},
    spl_token_interface::{instruction as classic, ID as CLASSIC_ID},
};

#[test]
fn each_discriminator_is_the_one_the_token_program_packs() {
    let a = [1u8; 32].into();
    let b = [2u8; 32].into();
    let c = [3u8; 32].into();
    let id = CLASSIC_ID;
    let cases: [(u8, u8); 12] = [
        (
            INITIALIZE_ACCOUNT3,
            classic::initialize_account3(&id, &a, &b, &c).unwrap().data[0],
        ),
        (
            INITIALIZE_MINT2,
            classic::initialize_mint2(&id, &a, &b, None, 6)
                .unwrap()
                .data[0],
        ),
        (
            APPROVE,
            classic::approve(&id, &a, &b, &c, &[], 1).unwrap().data[0],
        ),
        (REVOKE, classic::revoke(&id, &a, &c, &[]).unwrap().data[0]),
        (
            MINT_TO,
            classic::mint_to(&id, &a, &b, &c, &[], 1).unwrap().data[0],
        ),
        (
            BURN,
            classic::burn(&id, &a, &b, &c, &[], 1).unwrap().data[0],
        ),
        (
            CLOSE_ACCOUNT,
            classic::close_account(&id, &a, &b, &c, &[]).unwrap().data[0],
        ),
        (
            FREEZE_ACCOUNT,
            classic::freeze_account(&id, &a, &b, &c, &[]).unwrap().data[0],
        ),
        (
            THAW_ACCOUNT,
            classic::thaw_account(&id, &a, &b, &c, &[]).unwrap().data[0],
        ),
        (
            TRANSFER_CHECKED,
            classic::transfer_checked(&id, &a, &b, &c, &c, &[], 1, 2)
                .unwrap()
                .data[0],
        ),
        (SYNC_NATIVE, classic::sync_native(&id, &a).unwrap().data[0]),
        (
            SET_AUTHORITY,
            classic::set_authority(&id, &a, None, classic::AuthorityType::MintTokens, &c, &[])
                .unwrap()
                .data[0],
        ),
    ];
    for (ours, theirs) in cases {
        assert!(ours == theirs);
    }
}

#[test]
fn an_amount_is_the_discriminator_then_eight_little_endian_bytes() {
    let a = [1u8; 32].into();
    let b = [2u8; 32].into();
    let c = [3u8; 32].into();
    let amount = 0x0102_0304_0506_0708u64;
    let id = CLASSIC_ID;
    let id_2022 = TOKEN_2022_ID;
    assert!(
        amount_data(APPROVE, amount)[..]
            == classic::approve(&id, &a, &b, &c, &[], amount).unwrap().data[..]
    );
    assert!(
        amount_data(MINT_TO, amount)[..]
            == classic::mint_to(&id, &a, &b, &c, &[], amount).unwrap().data[..]
    );
    assert!(
        amount_data(BURN, amount)[..]
            == token_2022::burn(&id_2022, &a, &b, &c, &[], amount)
                .unwrap()
                .data[..]
    );
}

#[cfg(not(feature = "pinocchio"))]
#[test]
fn the_roles_are_the_account_metas_the_token_program_builds() {
    let key = crate::test_support::key;
    let (from, mint, to, authority) = (key(1), key(2), key(3), key(4));
    let built = classic::transfer_checked(&CLASSIC_ID, &from, &mint, &to, &authority, &[], 5, 6)
        .unwrap();
    let ours = [
        (from, Role::Writable),
        (mint, Role::Readonly),
        (to, Role::Writable),
        (authority, Role::ReadonlySigner),
    ];
    assert!(built.accounts.len() == ours.len());
    for (meta, (address, role)) in built.accounts.iter().zip(ours) {
        assert!(meta.pubkey == address);
        assert!(role.flags() == (meta.is_signer, meta.is_writable));
    }
}
