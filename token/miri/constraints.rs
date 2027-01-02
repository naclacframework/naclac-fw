//! The data reads behind the `token::` and `mint::` constraints.

use {
    crate::{
        constraints::{mint, token},
        prelude::{
            InterfaceAccount, NaclacError, UncheckedAccount, TOKEN_2022_PROGRAM_ID,
            TOKEN_PROGRAM_ID,
        },
        test_support::{account, key, mint_data, token_account_data, with_extensions},
        token::Mint,
    },
    naclac_core::constraint::{AccountConstraint, AccountConstraintInit},
};

#[test]
fn a_check_releases_the_data_so_the_account_can_be_checked_again() {
    let data = token_account_data(key(1), key(2), 5);
    let tokens = account(key(8), TOKEN_PROGRAM_ID, &data);
    let args = token::Args::default().authority(key(2));
    let check = <token::Constraint as AccountConstraint<UncheckedAccount>>::check;
    for _ in 0..2 {
        assert!(check(&tokens, &args) == Ok(()));
    }

    let minted = account(key(9), TOKEN_PROGRAM_ID, &mint_data(key(1), 6));
    let args = mint::Args::default().decimals(6).authority(Some(key(1)));
    let check = <mint::Constraint as AccountConstraint<UncheckedAccount>>::check;
    for _ in 0..2 {
        assert!(check(&minted, &args) == Ok(()));
    }
}

#[test]
fn a_short_account_is_an_error_not_an_out_of_bounds_read() {
    let short = account(key(8), TOKEN_PROGRAM_ID, &[0u8; 31]);
    let args = token::Args::default().authority(key(2));
    let check = <token::Constraint as AccountConstraint<UncheckedAccount>>::check;
    assert!(check(&short, &args) == Err(NaclacError::AccountDataTooSmall));

    let short = account(key(9), TOKEN_PROGRAM_ID, &[0u8; 44]);
    let args = mint::Args::default().decimals(6);
    let check = <mint::Constraint as AccountConstraint<UncheckedAccount>>::check;
    assert!(check(&short, &args) == Err(NaclacError::AccountDataTooSmall));
}

#[test]
fn init_reads_a_mint_that_a_wrapper_holds_and_can_still_write() {
    let data = with_extensions(mint_data(key(1), 6), 1, &[(1, &[0u8; 108])]);
    let minted = account(key(9), TOKEN_2022_PROGRAM_ID, &data);
    let Ok(mut held) = InterfaceAccount::<Mint>::try_from_mut(&minted, 0) else {
        panic!("a Token-2022 mint loads");
    };
    let args = token::Args::default().mint(minted);
    let space = <token::Constraint as AccountConstraintInit<UncheckedAccount>>::space;
    // SAFETY: the wrapper holds the mint but no reference into its data is live.
    assert!(unsafe { space(&args) } == Ok(178));
    core::hint::black_box(&mut *held);
}
