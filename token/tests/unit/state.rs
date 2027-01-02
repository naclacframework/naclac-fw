//! Unit tests for `src/state/`: the typed readers, the constraint checks, and the layout
//! validation against what the official token program accepts.

use alloc::vec;
use {
    super::*,
    crate::{
        prelude::{
            Discriminator, InterfaceAccount, ValidateInterfaceLayout, TOKEN_2022_PROGRAM_ID,
            TOKEN_PROGRAM_ID,
        },
        test_support::{account, key, mint_data, token_account_data, with_extensions},
    },
    alloc::vec::Vec,
    spl_token_2022_interface::{
        extension::{StateWithExtensions, StateWithExtensionsMut},
        state as official,
    },
};

type Mints = InterfaceAccount<Mint>;
type Tokens = InterfaceAccount<TokenAccount>;

fn official_mint(data: &[u8]) -> bool {
    StateWithExtensions::<official::Mint>::unpack(data).is_ok()
}

fn official_token_account(data: &[u8]) -> bool {
    StateWithExtensions::<official::Account>::unpack(data).is_ok()
}

fn our_mint(data: &[u8]) -> bool {
    <Mint as ValidateInterfaceLayout>::validate_interface_layout(data).is_ok()
}

fn our_token_account(data: &[u8]) -> bool {
    <TokenAccount as ValidateInterfaceLayout>::validate_interface_layout(data).is_ok()
}

fn token_account_view(data: &[u8]) -> TokenAccount {
    TokenAccount(data.try_into().unwrap_or_else(|_| panic!("not 165 bytes")))
}

fn mint_view(data: &[u8]) -> Mint {
    Mint(data.try_into().unwrap_or_else(|_| panic!("not 82 bytes")))
}

/// A token account with every field set, packed by the official layout.
fn full_token_account(state: official::AccountState) -> Vec<u8> {
    let mut data = vec![0u8; 165];
    let mut packed = StateWithExtensionsMut::<official::Account>::unpack_uninitialized(&mut data)
        .unwrap_or_else(|_| panic!("a zeroed account unpacks"));
    packed.base.mint = [1u8; 32].into();
    packed.base.owner = [2u8; 32].into();
    packed.base.amount = 0x0102_0304_0506_0708;
    packed.base.delegate = Some([3u8; 32].into()).into();
    packed.base.state = state;
    packed.base.is_native = Some(2_039_280).into();
    packed.base.delegated_amount = 0x1112_1314_1516_1718;
    packed.base.close_authority = Some([4u8; 32].into()).into();
    packed.pack_base();
    data
}

/// A mint with every field set, packed by the official layout.
fn full_mint() -> Vec<u8> {
    let mut data = vec![0u8; 82];
    let mut packed = StateWithExtensionsMut::<official::Mint>::unpack_uninitialized(&mut data)
        .unwrap_or_else(|_| panic!("a zeroed mint unpacks"));
    packed.base.mint_authority = Some([1u8; 32].into()).into();
    packed.base.supply = 0x0102_0304_0506_0708;
    packed.base.decimals = 9;
    packed.base.is_initialized = true;
    packed.base.freeze_authority = Some([2u8; 32].into()).into();
    packed.pack_base();
    data
}

#[test]
fn every_token_account_field_reads_what_the_official_layout_packed() {
    let account = token_account_view(&full_token_account(official::AccountState::Initialized));
    assert!(account.mint() == key(1));
    assert!(account.owner() == key(2));
    assert!(account.amount() == 0x0102_0304_0506_0708);
    assert!(account.delegate() == Some(key(3)));
    assert!(account.state() == 1);
    assert!(!account.is_frozen());
    assert!(account.is_native() == Some(2_039_280));
    assert!(account.delegated_amount() == 0x1112_1314_1516_1718);
    assert!(account.close_authority() == Some(key(4)));

    let frozen = token_account_view(&full_token_account(official::AccountState::Frozen));
    assert!(frozen.is_frozen());
}

#[test]
fn every_mint_field_reads_what_the_official_layout_packed() {
    let mint = mint_view(&full_mint());
    assert!(mint.mint_authority() == Some(key(1)));
    assert!(mint.supply() == 0x0102_0304_0506_0708);
    assert!(mint.decimals() == 9);
    assert!(mint.is_initialized());
    assert!(mint.freeze_authority() == Some(key(2)));
}

#[test]
fn unset_optional_fields_read_as_none() {
    let account = token_account_view(&token_account_data(key(1), key(2), 5));
    assert!(account.delegate().is_none());
    assert!(account.is_native().is_none());
    assert!(account.delegated_amount() == 0);
    assert!(account.close_authority().is_none());

    let mut data = mint_data(key(1), 6);
    data[..4].fill(0);
    let mint = mint_view(&data);
    assert!(mint.mint_authority().is_none());
    assert!(mint.freeze_authority().is_none());
}

#[test]
fn a_valid_account_is_accepted_by_the_official_layout_and_by_ours() {
    for data in [
        token_account_data(key(1), key(2), 5),
        full_token_account(official::AccountState::Initialized),
        full_token_account(official::AccountState::Frozen),
        with_extensions(token_account_data(key(1), key(2), 5), 2, &[(7, &[])]),
    ] {
        assert!(official_token_account(&data));
        assert!(our_token_account(&data));
    }
    for data in [
        mint_data(key(1), 6),
        full_mint(),
        with_extensions(mint_data(key(1), 6), 1, &[(3, &[7u8; 32])]),
    ] {
        assert!(official_mint(&data));
        assert!(our_mint(&data));
    }
}

#[test]
fn a_corrupt_token_account_is_rejected_like_the_official_layout_rejects_it() {
    for (offset, value) in [(72, 2), (73, 1), (108, 0), (108, 3), (109, 2), (129, 9)] {
        let mut data = token_account_data(key(1), key(2), 5);
        data[offset] = value;
        assert!(!official_token_account(&data));
        assert!(!our_token_account(&data));
    }
    for len in [0, 1, 82, 164] {
        let data = token_account_data(key(1), key(2), 5);
        assert!(!official_token_account(&data[..len]));
        assert!(!our_token_account(&data[..len]));
    }
}

#[test]
fn a_corrupt_mint_is_rejected_like_the_official_layout_rejects_it() {
    for (offset, value) in [(0, 2), (1, 1), (45, 0), (45, 2), (46, 2), (49, 1)] {
        let mut data = mint_data(key(1), 6);
        data[offset] = value;
        assert!(!official_mint(&data));
        assert!(!our_mint(&data));
    }
    for len in [0, 1, 81] {
        let data = mint_data(key(1), 6);
        assert!(!official_mint(&data[..len]));
        assert!(!our_mint(&data[..len]));
    }
}

#[test]
fn an_uninitialized_account_has_its_own_error() {
    let zeroed = [0u8; 165];
    let expected = Err(NaclacError::AccountNotInitialized);
    assert!(validate_token_account_layout(&zeroed, true) == expected);
    assert!(validate_mint_layout(&zeroed[..82], true) == expected);
}

#[test]
fn a_token_account_is_not_a_mint() {
    // A mint address may start with four zero bytes, and any byte of the owner can be chosen.
    let mut mint_address = [7u8; 32];
    mint_address[..4].fill(0);
    let mut owner = [0u8; 32];
    owner[13] = 1;
    let data = token_account_data(
        Address::new_from_array(mint_address),
        Address::new_from_array(owner),
        5,
    );
    assert!(official_token_account(&data));
    assert!(!official_mint(&data));
    assert!(!our_mint(&data));
}

#[test]
fn an_extended_token_account_is_not_a_mint() {
    let mut owner = [0u8; 32];
    owner[13] = 1;
    let mut base = token_account_data(key(0), Address::new_from_array(owner), 5);
    base[..4].fill(0);
    let data = with_extensions(base, 2, &[(7, &[])]);
    assert!(!official_mint(&data));
    assert!(!our_mint(&data));
}

#[test]
fn a_multisig_is_not_a_token_account() {
    // One of four signers is required. Their addresses, bytes 3 to 131, are chosen by whoever
    // creates the multisig, and read as the owner, amount and state of a token account.
    let mut data = vec![0u8; 355];
    data[..3].copy_from_slice(&[1, 4, 1]);
    data[3..32].fill(7);
    data[32..64].copy_from_slice(&key(2).to_bytes());
    data[64..72].fill(0xFF);
    data[108] = 1;
    assert!(!official_token_account(&data));
    assert!(!our_token_account(&data));
    let info = account(key(8), TOKEN_PROGRAM_ID, &data);
    let error = Tokens::try_from(&info, 1).err();
    assert!(error == Some(NaclacError::InvalidAccountDiscriminator.err(1)));
}

#[test]
fn only_the_multisig_length_is_refused_among_extended_token_accounts() {
    let mut data = with_extensions(token_account_data(key(1), key(2), 5), 2, &[]);
    for len in 166..=400 {
        data.resize(len, 0);
        assert!(our_token_account(&data) == (len != 355));
    }
}

#[test]
fn a_mint_longer_than_its_base_needs_the_account_type() {
    let extended = with_extensions(mint_data(key(1), 6), 1, &[(3, &[7u8; 32])]);
    let mut other_type = extended.clone();
    other_type[165] = 2;
    assert!(!official_mint(&other_type));
    assert!(!our_mint(&other_type));
    for len in 83..=165 {
        assert!(!official_mint(&extended[..len]));
        assert!(!our_mint(&extended[..len]));
    }
}

#[test]
fn check_mint_and_check_authority_compare_the_token_account_fields() {
    let data = token_account_data(key(1), key(2), 5);
    let wrong_mint = Err(NaclacError::ConstraintTokenMint);
    let wrong_authority = Err(NaclacError::ConstraintTokenAuthority);
    let too_small = Err(NaclacError::AccountDataTooSmall);
    assert!(TokenAccount::check_mint(&data, &key(1)) == Ok(()));
    assert!(TokenAccount::check_mint(&data, &key(2)) == wrong_mint);
    assert!(TokenAccount::check_authority(&data, &key(2)) == Ok(()));
    assert!(TokenAccount::check_authority(&data, &key(1)) == wrong_authority);
    assert!(TokenAccount::check_mint(&data[..31], &key(1)) == too_small);
    assert!(TokenAccount::check_authority(&data[..63], &key(2)) == too_small);
}

#[test]
fn the_optional_token_account_roles_are_compared_or_must_be_empty() {
    let data = full_token_account(official::AccountState::Initialized);
    let mut unset = data.clone();
    unset[72] = 0;
    unset[129] = 0;
    let wrong_delegate = Err(NaclacError::ConstraintTokenDelegate);
    assert!(TokenAccount::check_delegate(&data, Some(&key(3))) == Ok(()));
    assert!(TokenAccount::check_delegate(&data, Some(&key(4))) == wrong_delegate);
    assert!(TokenAccount::check_delegate(&data, None) == wrong_delegate);
    assert!(TokenAccount::check_delegate(&unset, None) == Ok(()));
    assert!(TokenAccount::check_delegate(&unset, Some(&key(3))) == wrong_delegate);

    let wrong_closer = Err(NaclacError::ConstraintTokenCloseAuthority);
    assert!(TokenAccount::check_close_authority(&data, Some(&key(4))) == Ok(()));
    assert!(TokenAccount::check_close_authority(&data, Some(&key(3))) == wrong_closer);
    assert!(TokenAccount::check_close_authority(&data, None) == wrong_closer);
    assert!(TokenAccount::check_close_authority(&unset, None) == Ok(()));
    assert!(TokenAccount::check_close_authority(&unset, Some(&key(4))) == wrong_closer);

    let too_small = Err(NaclacError::AccountDataTooSmall);
    assert!(TokenAccount::check_delegate(&unset[..164], None) == too_small);
    assert!(TokenAccount::check_close_authority(&unset[..164], None) == too_small);
}

#[test]
fn a_mint_can_be_required_to_have_no_authorities() {
    let data = full_mint();
    let mut unset = data.clone();
    unset[0] = 0;
    unset[46] = 0;
    let wrong_authority = Err(NaclacError::ConstraintMintAuthority);
    let wrong_freeze = Err(NaclacError::ConstraintMintFreezeAuthority);
    let too_small = Err(NaclacError::AccountDataTooSmall);
    assert!(Mint::check_no_authority(&unset) == Ok(()));
    assert!(Mint::check_no_authority(&data) == wrong_authority);
    assert!(Mint::check_no_authority(&unset[..81]) == too_small);
    assert!(Mint::check_no_freeze_authority(&unset) == Ok(()));
    assert!(Mint::check_no_freeze_authority(&data) == wrong_freeze);
    assert!(Mint::check_no_freeze_authority(&unset[..81]) == too_small);
}

#[test]
fn the_mint_checks_compare_the_mint_fields() {
    let data = full_mint();
    let wrong_decimals = Err(NaclacError::ConstraintMintDecimals);
    let wrong_authority = Err(NaclacError::ConstraintMintAuthority);
    let wrong_freeze = Err(NaclacError::ConstraintMintFreezeAuthority);
    let unset_authority = Err(NaclacError::Unauthorized);
    let too_small = Err(NaclacError::AccountDataTooSmall);
    assert!(Mint::check_decimals(&data, 9) == Ok(()));
    assert!(Mint::check_decimals(&data, 6) == wrong_decimals);
    assert!(Mint::check_authority(&data, &key(1)) == Ok(()));
    assert!(Mint::check_authority(&data, &key(2)) == wrong_authority);
    assert!(Mint::check_freeze_authority(&data, &key(2)) == Ok(()));
    assert!(Mint::check_freeze_authority(&data, &key(1)) == wrong_freeze);

    let mut unset = data.clone();
    unset[0] = 0;
    unset[46] = 0;
    assert!(Mint::check_authority(&unset, &key(1)) == unset_authority);
    assert!(Mint::check_freeze_authority(&unset, &key(2)) == unset_authority);

    let short = &data[..81];
    assert!(Mint::check_decimals(short, 9) == too_small);
    assert!(Mint::check_authority(short, &key(1)) == too_small);
    assert!(Mint::check_freeze_authority(short, &key(2)) == too_small);
}

#[test]
fn an_interface_account_accepts_either_token_program_and_no_other() {
    for owner in [TOKEN_PROGRAM_ID, TOKEN_2022_PROGRAM_ID] {
        let mint = account(key(9), owner, &mint_data(key(1), 6));
        assert!(Mints::try_from(&mint, 0).is_ok());
        let tokens = account(key(8), owner, &token_account_data(key(9), key(2), 5));
        assert!(Tokens::try_from(&tokens, 0).is_ok());
    }
    let mint = account(key(9), key(3), &mint_data(key(1), 6));
    let error = Mints::try_from(&mint, 3).err();
    assert!(error == Some(NaclacError::ConstraintOwner.err(3)));
    let tokens = account(key(8), key(3), &token_account_data(key(9), key(2), 5));
    let error = Tokens::try_from(&tokens, 4).err();
    assert!(error == Some(NaclacError::ConstraintOwner.err(4)));
}

#[test]
fn a_legacy_account_accepts_only_the_token_program_and_its_exact_length() {
    let wrong_owner = Err(NaclacError::ConstraintOwner.err(0));
    let data = token_account_data(key(9), key(2), 5);
    let legacy = account(key(8), TOKEN_PROGRAM_ID, &data);
    assert!(TokenAccount::validate_account(&legacy, 0) == Ok(()));

    let newer = account(key(8), TOKEN_2022_PROGRAM_ID, &data);
    assert!(TokenAccount::validate_account(&newer, 0) == wrong_owner);

    let longer = with_extensions(data, 2, &[(7, &[])]);
    let extended = account(key(8), TOKEN_PROGRAM_ID, &longer);
    assert!(TokenAccount::validate_account(&extended, 0).is_err());

    let mint = account(key(9), TOKEN_PROGRAM_ID, &mint_data(key(1), 6));
    assert!(Mint::validate_account(&mint, 0) == Ok(()));
    let newer_mint = account(key(9), TOKEN_2022_PROGRAM_ID, &mint_data(key(1), 6));
    assert!(Mint::validate_account(&newer_mint, 0) == wrong_owner);
}
