//! Reading the `TokenMetadata` extension of a Token-2022 mint. Its length varies, so it is not an
//! `Extension`: its texts are borrowed from the account's data and nothing is copied.

use {
    super::{tlv::find_mint_entry, TOKEN_METADATA_EXTENSION_TYPE},
    crate::{
        prelude::{
            Address, InterfaceAccount, NaclacAccount, NaclacError, Owner, Result,
            ToUncheckedAccount, TOKEN_2022_PROGRAM_ID,
        },
        token::Mint,
    },
};

/// A mint's `TokenMetadata`, borrowed from the account's data.
#[derive(Copy, Clone)]
pub struct TokenMetadata<'a> {
    pub update_authority: Option<Address>,
    pub mint: Address,
    pub name: &'a str,
    pub symbol: &'a str,
    pub uri: &'a str,
    additional: &'a [u8],
    additional_count: u32,
}

impl<'a> TokenMetadata<'a> {
    /// The key-value pairs beyond `name`, `symbol` and `uri`, in stored order.
    pub fn additional_fields(&self) -> AdditionalFields<'a> {
        AdditionalFields {
            rest: self.additional,
            left: self.additional_count,
        }
    }

    /// The value of the additional field `key`, or `None`.
    pub fn additional_field(&self, key: &str) -> Result<Option<&'a str>> {
        let mut rest = self.additional;
        for _ in 0..self.additional_count {
            let found = take_bytes(&mut rest)? == key.as_bytes();
            let value = take_bytes(&mut rest)?;
            if found {
                return Ok(Some(text(value)?));
            }
        }
        Ok(None)
    }

    /// The metadata in `data`, a mint's account data. The additional fields are checked only when
    /// they are read.
    fn of_mint(data: &'a [u8]) -> Result<Self> {
        let Some(mut rest) = find_mint_entry(data, TOKEN_METADATA_EXTENSION_TYPE)? else {
            return Err(NaclacError::ConstraintAccountIsNone.into());
        };
        let update_authority = *take_array::<32>(&mut rest)?;
        let mint = Address::new_from_array(*take_array(&mut rest)?);
        let name = take_text(&mut rest)?;
        let symbol = take_text(&mut rest)?;
        let uri = take_text(&mut rest)?;
        let additional_count = u32::from_le_bytes(*take_array(&mut rest)?);
        Ok(Self {
            update_authority: (update_authority != [0; 32])
                .then(|| Address::new_from_array(update_authority)),
            mint,
            name,
            symbol,
            uri,
            additional: rest,
            additional_count,
        })
    }
}

/// The additional fields of a [`TokenMetadata`] as `(key, value)`. Ends after an error.
pub struct AdditionalFields<'a> {
    rest: &'a [u8],
    left: u32,
}

impl<'a> Iterator for AdditionalFields<'a> {
    type Item = Result<(&'a str, &'a str)>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.left == 0 {
            return None;
        }
        let field = take_text(&mut self.rest)
            .and_then(|key| Ok((key, take_text(&mut self.rest)?)));
        self.left = if field.is_ok() { self.left - 1 } else { 0 };
        Some(field.map_err(Into::into))
    }
}

/// Reads the `TokenMetadata` of a loaded mint.
pub trait MintTokenMetadata {
    /// Runs `read` on the mint's metadata, with the account's data borrowed until it returns.
    /// Fails with `ConstraintOwner` on a mint Token-2022 does not own, and with
    /// `ConstraintAccountIsNone` on one without the extension.
    fn with_token_metadata<R>(
        &self,
        read: impl FnOnce(TokenMetadata<'_>) -> Result<R>,
    ) -> Result<R>;
}

impl MintTokenMetadata for InterfaceAccount<Mint> {
    fn with_token_metadata<R>(
        &self,
        read: impl FnOnce(TokenMetadata<'_>) -> Result<R>,
    ) -> Result<R> {
        // `InterfaceAccount<T>` also permits legacy Token accounts.
        if self.program_owner() != TOKEN_2022_PROGRAM_ID {
            return Err(NaclacError::ConstraintOwner.into());
        }
        if let Some(data) = self.held_data() {
            return read(TokenMetadata::of_mint(data)?);
        }
        let info = self.to_unchecked_account();
        let data = info.try_borrow_data()?;
        read(TokenMetadata::of_mint(&data)?)
    }
}

/// Splits `N` bytes off the front of `data`.
fn take_array<'a, const N: usize>(
    data: &mut &'a [u8],
) -> core::result::Result<&'a [u8; N], NaclacError> {
    let all = *data;
    let Some((taken, rest)) = all.split_first_chunk::<N>() else {
        return Err(NaclacError::InvalidAccountDiscriminator);
    };
    *data = rest;
    Ok(taken)
}

/// Splits a `u32` length, and that many bytes, off the front of `data`.
fn take_bytes<'a>(data: &mut &'a [u8]) -> core::result::Result<&'a [u8], NaclacError> {
    let len = u32::from_le_bytes(*take_array(data)?) as usize;
    let all = *data;
    let Some((taken, rest)) = all.split_at_checked(len) else {
        return Err(NaclacError::InvalidAccountDiscriminator);
    };
    *data = rest;
    Ok(taken)
}

fn text(bytes: &[u8]) -> core::result::Result<&str, NaclacError> {
    core::str::from_utf8(bytes).map_err(|_| NaclacError::InvalidUtf8)
}

fn take_text<'a>(data: &mut &'a [u8]) -> core::result::Result<&'a str, NaclacError> {
    text(take_bytes(data)?)
}
