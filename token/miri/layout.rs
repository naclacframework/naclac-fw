//! The pointer reads of `TokenAccount` and `Mint`, at every alignment and at the exact end of
//! an allocation.

use {
    crate::{
        prelude::InterfaceAccount,
        test_support::{account, key, mint_data, token_account_data},
        token::{Mint, TokenAccount},
    },
    alloc::boxed::Box,
};

type Mints = InterfaceAccount<Mint>;
type Tokens = InterfaceAccount<TokenAccount>;

#[test]
fn token_account_fields_read_at_every_alignment() {
    let data = token_account_data(key(1), key(2), 7);
    for shift in 0..8 {
        let mut buffer = [0u8; 173];
        buffer[shift..shift + 165].copy_from_slice(&data);
        let account: &TokenAccount = ::bytemuck::from_bytes(&buffer[shift..shift + 165]);
        assert!(account.mint() == key(1));
        assert!(account.owner() == key(2));
        assert!(account.amount() == 7);
        assert!(account.delegate().is_none());
        assert!(account.is_native().is_none());
        assert!(account.delegated_amount() == 0);
        assert!(account.close_authority().is_none());
    }
}

#[test]
fn mint_fields_read_at_every_alignment() {
    let data = mint_data(key(1), 6);
    for shift in 0..8 {
        let mut buffer = [0u8; 90];
        buffer[shift..shift + 82].copy_from_slice(&data);
        let mint: &Mint = ::bytemuck::from_bytes(&buffer[shift..shift + 82]);
        assert!(mint.mint_authority() == Some(key(1)));
        assert!(mint.supply() == 0);
        assert!(mint.decimals() == 6);
        assert!(mint.freeze_authority().is_none());
    }
}

#[test]
fn the_last_field_of_an_exact_allocation_is_in_bounds() {
    let mut account = Box::new(TokenAccount([0u8; 165]));
    account.0[129] = 1;
    account.0[133..].fill(9);
    assert!(account.close_authority() == Some(key(9)));

    let mut mint = Box::new(Mint([0u8; 82]));
    mint.0[46] = 1;
    mint.0[50..].fill(9);
    assert!(mint.freeze_authority() == Some(key(9)));
}

#[test]
fn a_loaded_interface_account_reads_the_account_it_was_loaded_from() {
    let program = crate::prelude::TOKEN_2022_PROGRAM_ID;
    let info = account(key(8), program, &token_account_data(key(1), key(2), 7));
    let tokens = Tokens::try_from(&info, 0).unwrap();
    assert!(tokens.mint() == key(1));
    assert!(tokens.amount() == 7);

    let info = account(key(9), program, &mint_data(key(1), 6));
    let mint = Mints::try_from(&info, 0).unwrap();
    assert!(mint.decimals() == 6);
}
