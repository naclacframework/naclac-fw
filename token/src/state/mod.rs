//! Token and Mint account layouts: typed readers over the raw SPL Token bytes, the constraint
//! checks behind the `token::*`/`mint::*` attributes, and the layout validation they share.

mod mint;
mod token_account;

pub use {mint::Mint, token_account::TokenAccount};

use crate::prelude::{Address, NaclacError};

/// The `N` bytes at `offset`. Panics if `data` is shorter than `offset + N`.
fn bytes_at<const N: usize>(data: &[u8], offset: usize) -> [u8; N] {
    data[offset..offset + N]
        .try_into()
        .unwrap_or_else(|_| panic!("slice length mismatch"))
}

/// Reads `COption<Address>` at `tag_offset`; returns `None` unless tag is `[1, 0, 0, 0]`.
fn read_coption_address(data: &[u8], tag_offset: usize) -> Option<Address> {
    if data[tag_offset..tag_offset + 4] != [1u8, 0, 0, 0] {
        return None;
    }
    Some(Address::new_from_array(bytes_at(data, tag_offset + 4)))
}

/// True when the `COption<Address>` at `tag_offset` is `expected`, where `None` is nobody.
fn coption_address_is(data: &[u8], tag_offset: usize, expected: Option<&Address>) -> bool {
    match expected {
        Some(address) => read_coption_address(data, tag_offset).as_ref() == Some(address),
        None => data[tag_offset..tag_offset + 4] == [0u8; 4],
    }
}

/// True only for canonical SPL `COption` tags `[0, 0, 0, 0]` and `[1, 0, 0, 0]`.
fn is_canonical_coption_tag(tag: &[u8]) -> bool {
    tag == [0u8, 0, 0, 0] || tag == [1u8, 0, 0, 0]
}

/// Length of a token multisig. No token account or mint ever has it: Token-2022 pads an account
/// whose extensions would reach it.
const MULTISIG_LEN: usize = 355;

/// Validates the 165-byte `TokenAccount` layout (longer when `!exact_len` for TLV bytes),
/// canonical `COption` tags, and `state` in `{1, 2}` (`0` returns `AccountNotInitialized`).
/// A multisig must be told apart by length: its creator chooses every byte checked here.
fn validate_token_account_layout(
    data: &[u8],
    exact_len: bool,
) -> core::result::Result<(), NaclacError> {
    let len_ok = if exact_len {
        data.len() == 165
    } else {
        data.len() == 165 || (data.len() > 165 && data.len() != MULTISIG_LEN)
    };
    if !len_ok {
        return Err(NaclacError::InvalidAccountDiscriminator);
    }
    if !is_canonical_coption_tag(&data[72..76]) // delegate
        || !is_canonical_coption_tag(&data[109..113]) // is_native
        || !is_canonical_coption_tag(&data[129..133])
    // close_authority
    {
        return Err(NaclacError::InvalidAccountDiscriminator);
    }
    match data[108] {
        0 => Err(NaclacError::AccountNotInitialized),
        1 | 2 => Ok(()),
        _ => Err(NaclacError::InvalidAccountDiscriminator),
    }
}

/// Validates the 82-byte `Mint` layout (or, when `!exact_len`, one with TLV bytes and the mint
/// account type at byte 165), canonical `COption` tags, and `is_initialized == 1` (`0` returns
/// `AccountNotInitialized`).
fn validate_mint_layout(data: &[u8], exact_len: bool) -> core::result::Result<(), NaclacError> {
    let len_ok = if exact_len {
        data.len() == 82
    } else {
        data.len() == 82 || (data.len() > 165 && data[165] == 1)
    };
    if !len_ok {
        return Err(NaclacError::InvalidAccountDiscriminator);
    }
    if !is_canonical_coption_tag(&data[0..4]) // mint_authority
        || !is_canonical_coption_tag(&data[46..50])
    // freeze_authority
    {
        return Err(NaclacError::InvalidAccountDiscriminator);
    }
    match data[45] {
        0 => Err(NaclacError::AccountNotInitialized),
        1 => Ok(()),
        _ => Err(NaclacError::InvalidAccountDiscriminator),
    }
}

#[cfg(kani)]
#[path = "../../kani/state.rs"]
mod kani_proofs;

#[cfg(test)]
#[path = "../../tests/unit/state.rs"]
mod tests;
