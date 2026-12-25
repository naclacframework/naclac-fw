//! Unit tests for `src/token/set_authority.rs`: the hand-encoded instruction against the official
//! builders.

use {
    super::*,
    crate::test_support::key,
    spl_token_2022_interface::{instruction as token_2022, ID as TOKEN_2022_ID},
    spl_token_interface::{instruction as classic, ID as CLASSIC_ID},
};

const TYPES: [AuthorityType; 4] = [
    AuthorityType::MintTokens,
    AuthorityType::FreezeAccount,
    AuthorityType::AccountOwner,
    AuthorityType::CloseAccount,
];

fn classic_type(authority_type: AuthorityType) -> classic::AuthorityType {
    match authority_type {
        AuthorityType::MintTokens => classic::AuthorityType::MintTokens,
        AuthorityType::FreezeAccount => classic::AuthorityType::FreezeAccount,
        AuthorityType::AccountOwner => classic::AuthorityType::AccountOwner,
        AuthorityType::CloseAccount => classic::AuthorityType::CloseAccount,
    }
}

fn token_2022_type(authority_type: AuthorityType) -> token_2022::AuthorityType {
    match authority_type {
        AuthorityType::MintTokens => token_2022::AuthorityType::MintTokens,
        AuthorityType::FreezeAccount => token_2022::AuthorityType::FreezeAccount,
        AuthorityType::AccountOwner => token_2022::AuthorityType::AccountOwner,
        AuthorityType::CloseAccount => token_2022::AuthorityType::CloseAccount,
    }
}

#[test]
fn the_data_is_what_both_token_programs_build() {
    let account = key(1);
    let authority = key(2);
    let new_authority = key(0xab);
    for authority_type in TYPES {
        for new in [None, Some(&new_authority)] {
            let (data, len) = instruction_data(authority_type, new);
            let classic_data = classic::set_authority(
                &CLASSIC_ID,
                &account,
                new,
                classic_type(authority_type),
                &authority,
                &[],
            )
            .unwrap()
            .data;
            let token_2022_data = token_2022::set_authority(
                &TOKEN_2022_ID,
                &account,
                new,
                token_2022_type(authority_type),
                &authority,
                &[],
            )
            .unwrap()
            .data;
            assert!(data[..len] == classic_data[..]);
            assert!(data[..len] == token_2022_data[..]);
        }
    }
}
