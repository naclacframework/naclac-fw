//! The unaligned extension reads, with each value at every offset and at the end of the data.

use crate::{
    prelude::{
        InterfaceAccount, MemoTransfer, MintCloseAuthority, TokenInterfaceAccountExtensions,
        TransferFeeAmount, TransferFeeConfig, TOKEN_2022_PROGRAM_ID,
    },
    test_support::{account, key, mint_data, token_account_data, with_extensions},
    token::{Mint, TokenAccount},
};

type Mints = InterfaceAccount<Mint>;
type Tokens = InterfaceAccount<TokenAccount>;

const MINT: u8 = 1;
const TOKEN_ACCOUNT: u8 = 2;

#[test]
fn a_token_account_extension_reads_at_every_offset() {
    let amount = 0x0102_0304_0506_0708u64.to_le_bytes();
    for shift in 0..8 {
        let padding = [0u8; 8];
        let entries: [(u16, &[u8]); 2] = [(8, &padding[..shift]), (2, &amount)];
        let base = token_account_data(key(1), key(2), 5);
        let data = with_extensions(base, TOKEN_ACCOUNT, &entries);
        let info = account(key(8), TOKEN_2022_PROGRAM_ID, &data);
        let tokens = Tokens::try_from(&info, 0).unwrap();
        let Ok(withheld) = tokens.get_extension::<TransferFeeAmount>() else {
            panic!("no withheld amount");
        };
        assert!(withheld.withheld_amount() == 0x0102_0304_0506_0708);
        let memo = tokens.get_extension::<MemoTransfer>();
        assert!(memo.is_ok() == (shift == 1));
        assert!(tokens.first_extension_outside(&[2, 8]).ok() == Some(None));
    }
}

#[test]
fn a_mint_extension_reads_to_the_last_byte() {
    let mut config = [0u8; 108];
    config[106..].copy_from_slice(&250u16.to_le_bytes());
    let entries: [(u16, &[u8]); 2] = [(3, &[7u8; 32]), (1, &config)];
    let data = with_extensions(mint_data(key(1), 6), MINT, &entries);
    let info = account(key(9), TOKEN_2022_PROGRAM_ID, &data);
    let mint = Mints::try_from(&info, 0).unwrap();
    let Ok(fees) = mint.get_extension::<TransferFeeConfig>() else {
        panic!("no fee config");
    };
    assert!(fees.newer_transfer_fee_basis_points() == 250);
    let Ok(close) = mint.get_extension::<MintCloseAuthority>() else {
        panic!("no close authority");
    };
    assert!(close.close_authority() == Some(key(7)));
}

#[test]
fn a_cut_off_entry_is_never_read_past_the_data() {
    let data = with_extensions(mint_data(key(1), 6), MINT, &[(3, &[7u8; 32])]);
    for len in 166..data.len() {
        let info = account(key(9), TOKEN_2022_PROGRAM_ID, &data[..len]);
        let mint = Mints::try_from(&info, 0).unwrap();
        assert!(mint.get_extension::<MintCloseAuthority>().is_err());
    }
}
