//! Unit tests for `src/token/transfer_checked.rs`: the hand-encoded instruction against the
//! official builders.

use {
    super::*,
    spl_token_2022_interface::{instruction as token_2022, ID as TOKEN_2022_ID},
    spl_token_interface::{instruction as classic, ID as CLASSIC_ID},
};

#[test]
fn the_instruction_data_is_what_both_token_programs_build() {
    let from = [1u8; 32].into();
    let mint = [2u8; 32].into();
    let to = [3u8; 32].into();
    let authority = [4u8; 32].into();
    let (amount, decimals) = (0x0102_0304_0506_0708u64, 9u8);
    let ours = transfer_checked_data(CheckedTransferParams { amount, decimals });
    let classic_data = classic::transfer_checked(
        &CLASSIC_ID,
        &from,
        &mint,
        &to,
        &authority,
        &[],
        amount,
        decimals,
    )
    .unwrap()
    .data;
    let token_2022_data = token_2022::transfer_checked(
        &TOKEN_2022_ID,
        &from,
        &mint,
        &to,
        &authority,
        &[],
        amount,
        decimals,
    )
    .unwrap()
    .data;
    assert!(ours[..] == classic_data[..]);
    assert!(ours[..] == token_2022_data[..]);
}
