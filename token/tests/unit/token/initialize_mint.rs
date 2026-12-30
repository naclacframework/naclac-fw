//! Unit tests for `src/token/initialize_mint.rs`: the hand-encoded instruction against the
//! official builders.

use {
    super::*,
    crate::test_support::key,
    spl_token_2022_interface::{instruction as token_2022, ID as TOKEN_2022_ID},
    spl_token_interface::{instruction as classic, ID as CLASSIC_ID},
};

#[test]
fn the_instruction_data_starts_with_what_both_token_programs_build() {
    let mint = [1u8; 32].into();
    let authority = [2u8; 32].into();
    let freeze = [0xAB; 32].into();
    for has_freeze in [false, true] {
        let ours_freeze = key(0xAB);
        let ours = initialize_mint_data(6, &key(2), has_freeze.then_some(&ours_freeze));
        let freeze_authority = has_freeze.then_some(&freeze);
        let classic_data =
            classic::initialize_mint2(&CLASSIC_ID, &mint, &authority, freeze_authority, 6)
                .unwrap()
                .data;
        let token_2022_data =
            token_2022::initialize_mint2(&TOKEN_2022_ID, &mint, &authority, freeze_authority, 6)
                .unwrap()
                .data;
        for built in [classic_data, token_2022_data] {
            assert!(ours[..built.len()] == built[..]);
            assert!(ours[built.len()..].iter().all(|byte| *byte == 0));
        }
    }
}
