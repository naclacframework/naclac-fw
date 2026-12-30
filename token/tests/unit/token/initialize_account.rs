//! Unit tests for `src/token/initialize_account.rs`: the hand-encoded instruction against the
//! official builders.

use {
    super::*,
    crate::test_support::key,
    spl_token_2022_interface::{instruction as token_2022, ID as TOKEN_2022_ID},
    spl_token_interface::{instruction as classic, ID as CLASSIC_ID},
};

#[test]
fn the_instruction_data_is_what_both_token_programs_build() {
    let account = [1u8; 32].into();
    let mint = [2u8; 32].into();
    let owner = [0xAB; 32].into();
    let ours = initialize_account_data(&key(0xAB));
    let classic_data = classic::initialize_account3(&CLASSIC_ID, &account, &mint, &owner)
        .unwrap()
        .data;
    let token_2022_data = token_2022::initialize_account3(&TOKEN_2022_ID, &account, &mint, &owner)
        .unwrap()
        .data;
    assert!(ours[..] == classic_data[..]);
    assert!(ours[..] == token_2022_data[..]);
}
