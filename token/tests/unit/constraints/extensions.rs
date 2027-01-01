//! Unit tests for `src/constraints/extensions.rs`: the lengths against those Token-2022 gives its
//! accounts, and what each extension key accepts on an existing account.

use {
    super::*,
    crate::{
        prelude::TOKEN_PROGRAM_ID,
        test_support::{account, key, mint_data, program, token_account_data, with_extensions},
    },
    alloc::vec::Vec,
    spl_token_2022_interface::{
        extension::{BaseStateWithExtensions, ExtensionType, StateWithExtensions},
        state,
    },
};

use alloc::vec;

const MINT: u8 = 1;
const TOKEN_ACCOUNT: u8 = 2;

fn mint_with(entries: &[(u16, &[u8])]) -> UncheckedAccount {
    let data = with_extensions(mint_data(key(1), 6), MINT, entries);
    account(key(5), TOKEN_2022_PROGRAM_ID, &data)
}

/// `len` bytes, those at `offset` being an address of `seed`s.
fn value_with(len: usize, offset: usize, seed: u8) -> Vec<u8> {
    let mut value = vec![0u8; len];
    value[offset..offset + 32].fill(seed);
    value
}

fn is_mismatch(outcome: Checked) -> bool {
    outcome == Err(NaclacError::ConstraintTokenExtension)
}

#[test]
fn a_mint_has_the_length_token_2022_gives_it() {
    macro_rules! check {
        ($($extension:ident = $official:ident),+ $(,)?) => {
            $(
                let official = ExtensionType::try_calculate_account_len::<state::Mint>(&[
                    ExtensionType::$official,
                ]);
                assert!(official.ok() == Some(extended_len(entry_len::<$extension>())));
            )+
        };
    }
    check!(
        TransferFeeConfig = TransferFeeConfig,
        MintCloseAuthority = MintCloseAuthority,
        DefaultAccountState = DefaultAccountState,
        NonTransferable = NonTransferable,
        InterestBearingConfig = InterestBearingConfig,
        PermanentDelegate = PermanentDelegate,
        TransferHook = TransferHook,
        MetadataPointer = MetadataPointer,
        GroupPointer = GroupPointer,
        GroupMemberPointer = GroupMemberPointer,
        TokenGroup = TokenGroup,
        ScaledUiAmountConfig = ScaledUiAmount,
        PausableConfig = Pausable,
        PermissionedBurnConfig = PermissionedBurn,
    );
}

#[test]
fn no_account_has_the_length_of_a_multisig() {
    assert!(extended_len(355 - 166) == 357);
    assert!(extended_len(354 - 166) == 354);
    assert!(extended_len(356 - 166) == 356);
}

#[test]
fn a_metadata_entry_has_the_length_of_the_official_one() {
    use spl_token_metadata_interface::state::TokenMetadata;

    let text = TokenMetadataInitializeParams {
        name: "name",
        symbol: "SYM",
        uri: "uri",
    };
    let official = TokenMetadata {
        name: text.name.into(),
        symbol: text.symbol.into(),
        uri: text.uri.into(),
        ..Default::default()
    };
    let data = mint_data(key(1), 6);
    let mint = StateWithExtensions::<state::Mint>::unpack(&data).unwrap();
    let len = mint.try_get_new_account_len_for_variable_len_extension(&official);
    assert!(len.ok() == Some(extended_len(metadata_entry_len(&text))));
}

#[test]
fn only_token_2022_creates_extensions() {
    let token_2022 = program(TOKEN_2022_PROGRAM_ID);
    assert!(token_2022_address(&token_2022) == Ok(TOKEN_2022_PROGRAM_ID));
    let classic = token_2022_address(&program(TOKEN_PROGRAM_ID));
    assert!(classic == Err(NaclacError::ProgramIdMismatch));
}

#[test]
fn a_token_account_with_a_fixed_owner_has_room_for_what_its_mint_requires() {
    let space_of = |mint: &UncheckedAccount| {
        // SAFETY: nothing else uses the mint.
        unsafe { immutable_owner_space(mint) }
    };
    let official = |extensions: &[ExtensionType]| {
        ExtensionType::try_calculate_account_len::<state::Account>(extensions).ok()
    };
    let plain = account(key(5), TOKEN_2022_PROGRAM_ID, &mint_data(key(1), 6));
    assert!(space_of(&plain).ok() == official(&[ExtensionType::ImmutableOwner]));

    let fee = vec![0u8; core::mem::size_of::<TransferFeeConfig>()];
    let with_fee = mint_with(&[(<TransferFeeConfig as Extension>::TYPE, &fee)]);
    let expected = official(&[
        ExtensionType::ImmutableOwner,
        ExtensionType::TransferFeeAmount,
    ]);
    assert!(space_of(&with_fee).ok() == expected);

    let bound = mint_with(&[(<NonTransferable as Extension>::TYPE, &[])]);
    let expected = official(&[
        ExtensionType::ImmutableOwner,
        ExtensionType::NonTransferableAccount,
    ]);
    assert!(space_of(&bound).ok() == expected);
}

/// Checks the key `$method` against its address at `$offset` of an entry of `$len` bytes.
macro_rules! address_key {
    ($method:ident, $entry_type:expr, $len:expr, $offset:literal) => {{
        let value = value_with($len, $offset, 7);
        let mint = mint_with(&[($entry_type, &value)]);
        let check = |expected| check_mint(&mint, |mint| mint.$method(expected));
        assert!(check(Some(key(7))) == Ok(()));
        assert!(is_mismatch(check(Some(key(8)))));
        assert!(is_mismatch(check(None)));

        let unset = vec![0u8; $len];
        for mint in [mint_with(&[($entry_type, &unset)]), mint_with(&[])] {
            let check = |expected| check_mint(&mint, |mint| mint.$method(expected));
            assert!(check(None) == Ok(()));
            assert!(is_mismatch(check(Some(key(7)))));
        }
    }};
    ($method:ident, $extension:ident, $offset:literal) => {
        address_key!(
            $method,
            <$extension as Extension>::TYPE,
            core::mem::size_of::<$extension>(),
            $offset
        )
    };
}

#[test]
fn every_address_key_reads_its_own_field() {
    address_key!(transfer_fee_config_authority, TransferFeeConfig, 0);
    address_key!(
        transfer_fee_withdraw_withheld_authority,
        TransferFeeConfig,
        32
    );
    address_key!(close_authority, MintCloseAuthority, 0);
    address_key!(interest_bearing_rate_authority, InterestBearingConfig, 0);
    address_key!(permanent_delegate, PermanentDelegate, 0);
    address_key!(transfer_hook_authority, TransferHook, 0);
    address_key!(transfer_hook_program_id, TransferHook, 32);
    address_key!(metadata_pointer_authority, MetadataPointer, 0);
    address_key!(metadata_pointer_metadata_address, MetadataPointer, 32);
    address_key!(group_pointer_authority, GroupPointer, 0);
    address_key!(group_pointer_group_address, GroupPointer, 32);
    address_key!(group_member_pointer_authority, GroupMemberPointer, 0);
    address_key!(group_member_pointer_member_address, GroupMemberPointer, 32);
    address_key!(scaled_ui_amount_authority, ScaledUiAmountConfig, 0);
    address_key!(pausable, PausableConfig, 0);
    address_key!(permissioned_burn, PermissionedBurnConfig, 0);
    address_key!(group_update_authority, TokenGroup, 0);
    address_key!(
        metadata_update_authority,
        TOKEN_METADATA_EXTENSION_TYPE,
        80,
        0
    );
}

#[test]
fn a_cut_off_entry_is_an_error_and_not_a_missing_one() {
    let mint = mint_with(&[(<TransferHook as Extension>::TYPE, &[7; 40])]);
    let outcome = check_mint(&mint, |mint| mint.transfer_hook_program_id(None));
    assert!(outcome == Err(NaclacError::InvalidAccountDiscriminator));
}

#[test]
fn the_state_of_new_accounts_is_initialized_unless_the_mint_says_otherwise() {
    let frozen = mint_with(&[(<DefaultAccountState as Extension>::TYPE, &[2])]);
    for (mint, state, other) in [
        (frozen, AccountState::Frozen, AccountState::Initialized),
        (
            mint_with(&[]),
            AccountState::Initialized,
            AccountState::Frozen,
        ),
    ] {
        assert!(check_mint(&mint, |mint| mint.default_account_state(state)) == Ok(()));
        let outcome = check_mint(&mint, |mint| mint.default_account_state(other));
        assert!(is_mismatch(outcome));
    }
}

#[test]
fn a_flag_needs_its_extension() {
    let bound = mint_with(&[(<NonTransferable as Extension>::TYPE, &[])]);
    assert!(check_mint(&bound, |mint| mint.non_transferable()) == Ok(()));
    let outcome = check_mint(&mint_with(&[]), |mint| mint.non_transferable());
    assert!(is_mismatch(outcome));
}

#[test]
fn an_extension_outside_the_allowed_ones_is_refused() {
    let hook = <TransferHook as Extension>::TYPE;
    let mint = mint_with(&[(hook, &[0; 64])]);
    assert!(check_mint(&mint, |mint| mint.allowed_extensions(&[hook])) == Ok(()));
    let outcome = check_mint(&mint, |mint| mint.allowed_extensions(&[]));
    assert!(is_mismatch(outcome));
    assert!(check_mint(&mint_with(&[]), |mint| mint.allowed_extensions(&[])) == Ok(()));
}

#[test]
fn a_mint_of_the_classic_token_program_has_no_extensions() {
    let mint = account(key(5), TOKEN_PROGRAM_ID, &mint_data(key(1), 6));
    let outcome = check_mint(&mint, |mint| {
        mint.close_authority(None)?;
        mint.allowed_extensions(&[])?;
        mint.default_account_state(AccountState::Initialized)
    });
    assert!(outcome == Ok(()));
    let outcome = check_mint(&mint, |mint| mint.close_authority(Some(key(7))));
    assert!(is_mismatch(outcome));
}

#[test]
fn a_fixed_owner_is_told_from_one_that_can_change() {
    let fixed = [(<ImmutableOwner as Extension>::TYPE, &[][..])];
    for (owner, entries, expected) in [
        (TOKEN_2022_PROGRAM_ID, &fixed[..], true),
        (TOKEN_2022_PROGRAM_ID, &fixed[..0], false),
    ] {
        let data = token_account_data(key(1), key(2), 5);
        let data = with_extensions(data, TOKEN_ACCOUNT, entries);
        let outcome = check_token(&account(key(8), owner, &data), |t| t.immutable_owner());
        assert!((outcome == Ok(())) == expected);
        assert!(is_mismatch(outcome) != expected);
    }
    let classic = token_account_data(key(1), key(2), 5);
    let classic = account(key(8), TOKEN_PROGRAM_ID, &classic);
    assert!(is_mismatch(check_token(&classic, |t| t.immutable_owner())));
}
