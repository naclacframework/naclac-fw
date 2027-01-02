//! Unit tests for `src/extensions`: the TLV parser against accounts built by the official layout.
//! The extension layouts and the CPI helpers have their own files.

mod instructions;
mod layouts;
mod program_guard;
mod token_metadata_reader;

use alloc::vec;
use {
    super::{
        account_size::token_account_space,
        read::first_extension_outside,
        tlv::{find_extension_bytes, get_extension, EXTENSION_BASE_OFFSET},
        *,
    },
    crate::{
        prelude::{
            InterfaceAccount, NaclacError, ProgramError, TOKEN_2022_PROGRAM_ID, TOKEN_PROGRAM_ID,
        },
        test_support::{account, key, mint_data, token_account_data, with_extensions},
        token::{Mint, TokenAccount},
    },
    alloc::vec::Vec,
    spl_token_2022_interface::{
        extension::{
            self as official, BaseStateWithExtensions, BaseStateWithExtensionsMut, ExtensionType,
            StateWithExtensions, StateWithExtensionsMut,
        },
        state,
    },
};

type Tokens = InterfaceAccount<TokenAccount>;

const MINT: u8 = 1;
const TOKEN_ACCOUNT: u8 = 2;
const ALLOWED: &[u16] = &[18, 19];

/// A mint holding the entries `(type, value length)`, every value zeroed.
fn mint_with(entries: &[(u16, usize)]) -> Vec<u8> {
    let mut data = vec![0u8; EXTENSION_BASE_OFFSET];
    data.push(MINT);
    for &(entry_type, len) in entries {
        data.extend_from_slice(&entry_type.to_le_bytes());
        data.extend_from_slice(&(len as u16).to_le_bytes());
        data.resize(data.len() + len, 0);
    }
    data
}

fn outcome(data: &[u8]) -> Option<Option<u16>> {
    first_extension_outside(data, 82, MINT, ALLOWED).ok()
}

/// A mint with `MintCloseAuthority` and `MetadataPointer`, built by the official layout.
fn official_mint() -> Vec<u8> {
    let types = [
        ExtensionType::MintCloseAuthority,
        ExtensionType::MetadataPointer,
    ];
    let len = ExtensionType::try_calculate_account_len::<state::Mint>(&types)
        .unwrap_or_else(|_| panic!("sized extensions"));
    let mut data = vec![0u8; len];
    let mut mint = StateWithExtensionsMut::<state::Mint>::unpack_uninitialized(&mut data)
        .unwrap_or_else(|_| panic!("a zeroed mint unpacks"));
    let close = mint
        .init_extension::<official::mint_close_authority::MintCloseAuthority>(true)
        .unwrap_or_else(|_| panic!("room for the extension"));
    bytemuck::bytes_of_mut(close).fill(7);
    let pointer = mint
        .init_extension::<official::metadata_pointer::MetadataPointer>(true)
        .unwrap_or_else(|_| panic!("room for the extension"));
    bytemuck::bytes_of_mut(pointer).fill(8);
    mint.base.decimals = 6;
    mint.base.is_initialized = true;
    mint.pack_base();
    mint.init_account_type()
        .unwrap_or_else(|_| panic!("mint extensions"));
    data
}

/// The length Token-2022 itself computes for a token account of the mint whose data is `mint`.
fn official_account_len(mint: &[u8]) -> usize {
    official::account_len::try_calculate_account_len_from_mint_data(mint, &[])
        .unwrap_or_else(|_| panic!("a mint Token-2022 can size"))
}

#[test]
fn a_token_account_is_sized_as_token_2022_requires_for_its_mint() {
    let types = [
        ExtensionType::TransferFeeConfig,
        ExtensionType::MintCloseAuthority,
        ExtensionType::ConfidentialTransferMint,
        ExtensionType::DefaultAccountState,
        ExtensionType::NonTransferable,
        ExtensionType::InterestBearingConfig,
        ExtensionType::PermanentDelegate,
        ExtensionType::TransferHook,
        ExtensionType::ConfidentialTransferFeeConfig,
        ExtensionType::MetadataPointer,
        ExtensionType::TokenMetadata,
        ExtensionType::GroupPointer,
        ExtensionType::TokenGroup,
        ExtensionType::GroupMemberPointer,
        ExtensionType::TokenGroupMember,
        ExtensionType::ConfidentialMintBurn,
        ExtensionType::ScaledUiAmount,
        ExtensionType::Pausable,
        ExtensionType::PermissionedBurn,
    ];
    let mint = |entries: &[(u16, &[u8])]| with_extensions(mint_data(key(1), 6), MINT, entries);
    for extension in types {
        let data = mint(&[(extension as u16, &[0u8; 4])]);
        assert!(token_account_space(&data) == Ok(official_account_len(&data)));
    }
    let entries: Vec<(u16, &[u8])> = types.iter().map(|&t| (t as u16, &[0u8; 4][..])).collect();
    let all = mint(&entries);
    assert!(token_account_space(&all) == Ok(official_account_len(&all)));
    assert!(token_account_space(&mint_data(key(1), 6)) == Ok(165));
}

#[test]
fn a_token_account_is_not_sized_from_a_malformed_mint() {
    let mut data = mint_with(&[(1, 108)]);
    data.truncate(data.len() - 1);
    let error = Err(NaclacError::InvalidAccountDiscriminator);
    assert!(token_account_space(&data) == error);
}

#[test]
fn the_extensions_of_an_official_mint_are_found_with_their_values() {
    let data = official_mint();
    let Ok(close) = get_extension::<MintCloseAuthority>(&data, 82) else {
        panic!("no close authority");
    };
    assert!(close.close_authority() == Some(key(7)));
    let Ok(pointer) = get_extension::<MetadataPointer>(&data, 82) else {
        panic!("no metadata pointer");
    };
    assert!(pointer.metadata_address() == Some(key(8)));
    let outside = |allowed: &[u16]| first_extension_outside(&data, 82, MINT, allowed).ok();
    assert!(outside(&[3, 18]) == Some(None));
    assert!(outside(&[3]) == Some(Some(18)));
    assert!(outside(&[]) == Some(Some(3)));
}

#[test]
fn an_absent_extension_and_one_of_the_other_account_kind_are_errors() {
    let data = official_mint();
    assert!(matches!(
        get_extension::<PermanentDelegate>(&data, 82),
        Err(NaclacError::ConstraintAccountIsNone)
    ));
    assert!(matches!(
        get_extension::<TransferFeeAmount>(&data, 82),
        Err(NaclacError::InvalidAccountDiscriminator)
    ));
    assert!(matches!(
        get_extension::<MintCloseAuthority>(&data[..82], 82),
        Err(NaclacError::ConstraintAccountIsNone)
    ));
}

#[test]
fn an_entry_of_the_wrong_length_is_rejected() {
    for len in [0, 31, 33] {
        let value = vec![7u8; len];
        let data = with_extensions(mint_data(key(1), 6), MINT, &[(3, &value)]);
        assert!(matches!(
            get_extension::<MintCloseAuthority>(&data, 82),
            Err(NaclacError::InvalidAccountDiscriminator)
        ));
    }
}

#[test]
fn a_truncated_account_never_yields_more_than_the_official_layout_does() {
    let data = official_mint();
    for len in 82..=data.len() {
        let cut = &data[..len];
        let Ok(ours) = find_extension_bytes::<MetadataPointer>(cut, 82) else {
            continue;
        };
        let theirs = StateWithExtensions::<state::Mint>::unpack(cut)
            .unwrap_or_else(|_| panic!("ours found an entry the official layout cannot unpack"));
        let bytes = theirs
            .get_extension_bytes::<official::metadata_pointer::MetadataPointer>()
            .unwrap_or_else(|_| panic!("ours found an entry the official layout does not"));
        assert!(ours == bytes);
    }
    assert!(find_extension_bytes::<MetadataPointer>(&data, 82).is_ok());
}

#[test]
fn an_unextended_mint_has_nothing_outside() {
    assert!(outcome(&[0u8; 82]) == Some(None));
    assert!(outcome(&[0u8; EXTENSION_BASE_OFFSET]) == Some(None));
}

#[test]
fn allowed_entries_only_has_nothing_outside() {
    let data = mint_with(&[(18, 64), (19, 10)]);
    assert!(outcome(&data) == Some(None));
}

#[test]
fn reports_the_first_entry_outside_the_allowed_set() {
    let data = mint_with(&[(18, 64), (12, 32), (1, 108)]);
    assert!(outcome(&data) == Some(Some(12)));
}

#[test]
fn entries_after_the_uninitialized_marker_are_not_read() {
    let mut data = mint_with(&[(18, 64)]);
    data.extend_from_slice(&[0, 0, 0, 0]);
    data.extend_from_slice(&1u16.to_le_bytes());
    data.extend_from_slice(&0u16.to_le_bytes());
    assert!(outcome(&data) == Some(None));
}

#[test]
fn a_tail_too_short_for_an_entry_ends_them() {
    for tail in [&[7u8][..], &[0, 0], &[0, 0, 0]] {
        let mut data = mint_with(&[(18, 64)]);
        data.extend_from_slice(tail);
        assert!(outcome(&data) == Some(None));
    }
}

/// Token-2022 appends two zero bytes where an account would otherwise have a multisig's length.
#[test]
fn the_padding_token_2022_adds_at_a_multisigs_length_ends_the_entries() {
    let types = [
        ExtensionType::TransferFeeConfig,
        ExtensionType::PermanentDelegate,
        ExtensionType::NonTransferable,
        ExtensionType::Pausable,
    ];
    let len = ExtensionType::try_calculate_account_len::<state::Mint>(&types)
        .unwrap_or_else(|_| panic!("sized extensions"));
    let entries: [(u16, &[u8]); 4] = [
        (1, &[0u8; 108]),
        (12, &[0u8; 32]),
        (9, &[]),
        (26, &[0u8; 33]),
    ];
    let mut data = with_extensions(mint_data(key(1), 6), MINT, &entries);
    data.extend_from_slice(&[0, 0]);
    assert!(data.len() == len && len == 357);
    assert!(StateWithExtensions::<state::Mint>::unpack(&data).is_ok());
    assert!(matches!(
        get_extension::<MintCloseAuthority>(&data, 82),
        Err(NaclacError::ConstraintAccountIsNone)
    ));
    assert!(first_extension_outside(&data, 82, MINT, &[1, 9, 12, 26]) == Ok(None));
    assert!(token_account_space(&data) == Ok(official_account_len(&data)));
}

#[test]
fn a_malformed_region_is_an_error_not_an_empty_one() {
    let mut padded = mint_with(&[(18, 64)]);
    padded[100] = 1;
    assert!(outcome(&padded).is_none());

    let mut wrong_type = mint_with(&[(18, 64)]);
    wrong_type[EXTENSION_BASE_OFFSET] = TOKEN_ACCOUNT;
    assert!(outcome(&wrong_type).is_none());

    let mut truncated = mint_with(&[(18, 64)]);
    truncated.truncate(truncated.len() - 1);
    assert!(outcome(&truncated).is_none());

    let mut cut_header = mint_with(&[(18, 64)]);
    cut_header.extend_from_slice(&[12, 0]);
    assert!(outcome(&cut_header).is_none());
}

#[test]
fn an_interface_mint_reads_extensions_only_under_token_2022() {
    let data = with_extensions(mint_data(key(1), 6), MINT, &[(3, &[7u8; 32])]);

    let newer = account(key(9), TOKEN_2022_PROGRAM_ID, &data);
    let mint = InterfaceAccount::<Mint>::try_from(&newer, 0).unwrap();
    let Ok(close) = mint.get_extension::<MintCloseAuthority>() else {
        panic!("no close authority");
    };
    assert!(close.close_authority() == Some(key(7)));
    assert!(mint.first_extension_outside(&[]).ok() == Some(Some(3)));

    let legacy = account(key(9), TOKEN_PROGRAM_ID, &data);
    let mint = InterfaceAccount::<Mint>::try_from(&legacy, 0).unwrap();
    let wrong_owner = ProgramError::from(NaclacError::ConstraintOwner);
    let error = mint.get_extension::<MintCloseAuthority>().err();
    assert!(error == Some(wrong_owner));
    assert!(mint.first_extension_outside(&[]).ok() == Some(None));
}

#[test]
fn an_interface_token_account_reads_its_own_extensions() {
    let base = token_account_data(key(9), key(2), 5);
    let data = with_extensions(base, TOKEN_ACCOUNT, &[(8, &[1])]);
    let info = account(key(8), TOKEN_2022_PROGRAM_ID, &data);
    let tokens = Tokens::try_from(&info, 0).unwrap();
    let Ok(memo) = tokens.get_extension::<MemoTransfer>() else {
        panic!("no memo transfer");
    };
    assert!(memo.require_incoming_transfer_memos());
    assert!(tokens.first_extension_outside(&[8]).ok() == Some(None));
}
