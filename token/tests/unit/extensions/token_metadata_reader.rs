//! Unit tests for `src/extensions/token_metadata_reader.rs`, against mints built by the official
//! layout.

use alloc::vec;
use {
    super::MINT,
    crate::{
        extensions::{MintTokenMetadata, TokenMetadata, TOKEN_METADATA_EXTENSION_TYPE},
        prelude::{
            Address, InterfaceAccount, NaclacError, ProgramError, Result, TOKEN_2022_PROGRAM_ID,
            TOKEN_PROGRAM_ID,
        },
        test_support::{account, key, mint_data, with_extensions},
        token::Mint,
    },
    alloc::vec::Vec,
    spl_token_2022_interface::{
        extension::{
            BaseStateWithExtensions, BaseStateWithExtensionsMut, StateWithExtensions,
            StateWithExtensionsMut,
        },
        state,
    },
    spl_token_metadata_interface::state::TokenMetadata as OfficialMetadata,
};

fn official() -> OfficialMetadata {
    let Ok(update_authority) = Some([3; 32].into()).try_into() else {
        panic!("a non-zero address");
    };
    OfficialMetadata {
        update_authority,
        mint: [2; 32].into(),
        name: "Naclac".into(),
        symbol: "NAC".into(),
        uri: "https://example.invalid/nac.json".into(),
        additional_metadata: vec![
            ("speed".into(), "fast".into()),
            ("level".into(), "7".into()),
        ],
    }
}

/// A mint holding `metadata`, built by the official layout.
fn mint_holding(metadata: &OfficialMetadata) -> Vec<u8> {
    let unextended = mint_data(key(1), 6);
    let len = StateWithExtensions::<state::Mint>::unpack(&unextended)
        .and_then(|mint| mint.try_get_new_account_len_for_variable_len_extension(metadata))
        .unwrap_or_else(|_| panic!("a mint Token-2022 can size"));
    let mut data = vec![0u8; len];
    let mut mint = StateWithExtensionsMut::<state::Mint>::unpack_uninitialized(&mut data)
        .unwrap_or_else(|_| panic!("a zeroed mint unpacks"));
    mint.init_variable_len_extension(metadata, false)
        .unwrap_or_else(|_| panic!("room for the extension"));
    mint.base.is_initialized = true;
    mint.pack_base();
    mint.init_account_type()
        .unwrap_or_else(|_| panic!("mint extensions"));
    data
}

/// Runs `read` on the metadata of a loaded mint holding `data`, owned by `owner`.
fn read_mint<R>(
    owner: Address,
    data: &[u8],
    read: impl FnOnce(TokenMetadata<'_>) -> Result<R>,
) -> Result<R> {
    let info = account(key(9), owner, data);
    let mint = InterfaceAccount::<Mint>::try_from(&info, 0).unwrap();
    mint.with_token_metadata(read)
}

#[test]
fn the_metadata_of_an_official_mint_is_read() {
    let data = mint_holding(&official());
    let outcome = read_mint(TOKEN_2022_PROGRAM_ID, &data, |metadata| {
        assert!(metadata.update_authority == Some(key(3)));
        assert!(metadata.mint == key(2));
        assert!(metadata.name == "Naclac");
        assert!(metadata.symbol == "NAC");
        assert!(metadata.uri == "https://example.invalid/nac.json");
        let fields: Result<Vec<_>> = metadata.additional_fields().collect();
        assert!(fields == Ok(vec![("speed", "fast"), ("level", "7")]));
        assert!(metadata.additional_field("level") == Ok(Some("7")));
        assert!(metadata.additional_field("speed") == Ok(Some("fast")));
        assert!(metadata.additional_field("spee") == Ok(None));
        Ok(())
    });
    assert!(outcome == Ok(()));
}

#[test]
fn unset_metadata_has_no_authority_no_texts_and_no_fields() {
    let data = mint_holding(&OfficialMetadata::default());
    let outcome = read_mint(TOKEN_2022_PROGRAM_ID, &data, |metadata| {
        assert!(metadata.update_authority.is_none());
        assert!(metadata.name.is_empty() && metadata.symbol.is_empty() && metadata.uri.is_empty());
        assert!(metadata.additional_fields().next().is_none());
        assert!(metadata.additional_field("") == Ok(None));
        Ok(())
    });
    assert!(outcome == Ok(()));
}

#[test]
fn a_mint_without_the_extension_and_a_classic_one_are_errors() {
    let plain = mint_data(key(1), 6);
    let missing = read_mint(TOKEN_2022_PROGRAM_ID, &plain, |_| Ok(()));
    assert!(missing == Err(ProgramError::from(NaclacError::ConstraintAccountIsNone)));

    let data = mint_holding(&official());
    let classic = read_mint(TOKEN_PROGRAM_ID, &data, |_| Ok(()));
    assert!(classic == Err(ProgramError::from(NaclacError::ConstraintOwner)));
}

#[test]
fn a_cut_off_or_non_utf8_entry_is_an_error() {
    let data = mint_holding(&official());
    let mint = StateWithExtensions::<state::Mint>::unpack(&data).unwrap();
    let value = mint.get_extension_bytes::<OfficialMetadata>().unwrap();
    let read_all = |value: &[u8]| {
        let entries = [(TOKEN_METADATA_EXTENSION_TYPE, value)];
        let data = with_extensions(mint_data(key(1), 6), MINT, &entries);
        read_mint(TOKEN_2022_PROGRAM_ID, &data, |metadata| {
            metadata.additional_field("absent")?;
            metadata
                .additional_fields()
                .try_for_each(|field| field.map(drop))
        })
    };
    let malformed = Err(ProgramError::from(NaclacError::InvalidAccountDiscriminator));
    for len in 0..value.len() {
        assert!(read_all(&value[..len]) == malformed);
    }
    assert!(read_all(value) == Ok(()));

    // The name's first byte follows the two addresses and the name's length.
    let mut value = value.to_vec();
    value[68] = 0xff;
    assert!(read_all(&value) == Err(ProgramError::from(NaclacError::InvalidUtf8)));
}
