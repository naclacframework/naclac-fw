//! The token metadata interface CPIs Token-2022 serves (`Initialize`, `UpdateField`,
//! `RemoveKey`, `UpdateAuthority`, `Emit`), with the data encoded here. `UpdateField` and
//! `RemoveKey` resize the metadata account in place without a payer, so it must be pre-funded
//! for rent exemption at its maximum size.

use {
    super::{
        instruction::{optional_address, send_as, AUTHORIZED},
        Token2022Program,
    },
    crate::{
        cpi::{with_data, DataBuf, STACK_DATA_LEN},
        prelude::{Address, CpiHandle, CpiHandleMut, CpiSigner, Result},
        token::invoke::Role,
    },
};

/// A metadata field to update: a base field, or the additional field with this key.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Field<'a> {
    Name,
    Symbol,
    Uri,
    Key(&'a str),
}

/// The first 8 bytes of the SHA-256 of `spl_token_metadata_interface:` and the instruction name.
const INITIALIZE: [u8; 8] = [210, 225, 30, 162, 88, 184, 77, 141];
const UPDATE_FIELD: [u8; 8] = [221, 233, 49, 45, 181, 202, 220, 200];
const REMOVE_KEY: [u8; 8] = [234, 18, 32, 56, 89, 141, 37, 181];
const UPDATE_AUTHORITY: [u8; 8] = [215, 228, 166, 228, 84, 100, 86, 123];
const EMIT: [u8; 8] = [250, 166, 180, 250, 13, 12, 184, 70];

/// The roles of `[metadata, update authority, mint, mint authority]`.
pub(crate) const TOKEN_METADATA_ROLES: [Role; 4] = [
    Role::Writable,
    Role::Readonly,
    Role::Readonly,
    Role::ReadonlySigner,
];

/// The roles of `[metadata]` for `Emit`.
pub(crate) const TOKEN_METADATA_EMIT_ROLES: [Role; 1] = [Role::Readonly];

/// Where instruction data is appended: a buffer of its own, or the data of a batch.
pub(crate) trait DataSink {
    fn put(&mut self, bytes: &[u8]) -> Result<()>;
}

impl<const N: usize> DataSink for DataBuf<N> {
    /// What does not fit makes `bytes()` fail.
    #[inline(always)]
    fn put(&mut self, bytes: &[u8]) -> Result<()> {
        self.extend_from_slice(bytes);
        Ok(())
    }
}

/// Appends `Initialize`: the name, the symbol and the URI, each after its length as a `u32`.
#[inline(always)]
pub(crate) fn put_token_metadata_setup(
    data: &mut impl DataSink,
    params: TokenMetadataInitializeParams<'_>,
) -> Result<()> {
    data.put(&INITIALIZE)?;
    for text in [params.name, params.symbol, params.uri] {
        data.put(&(text.len() as u32).to_le_bytes())?;
        data.put(text.as_bytes())?;
    }
    Ok(())
}

/// Appends `text` as Borsh writes a string: its length as a `u32`, then its bytes.
fn push_string(data: &mut DataBuf<STACK_DATA_LEN>, text: &str) {
    data.extend_from_slice(&(text.len() as u32).to_le_bytes());
    data.extend_from_slice(text.as_bytes());
}

/// Passes `send` the data of `Initialize`.
pub(crate) fn with_token_metadata_setup_data<R>(
    params: TokenMetadataInitializeParams<'_>,
    send: impl FnOnce(&[u8]) -> Result<R>,
) -> Result<R> {
    with_data::<STACK_DATA_LEN, R>(|data| put_token_metadata_setup(data, params), send)
}

/// Passes `send` the data of `UpdateField`: the field's number, its key if it is an additional
/// one, then the value.
pub(crate) fn with_token_metadata_field_data<R>(
    field: Field<'_>,
    value: &str,
    send: impl FnOnce(&[u8]) -> Result<R>,
) -> Result<R> {
    let (number, key) = match field {
        Field::Name => (0, None),
        Field::Symbol => (1, None),
        Field::Uri => (2, None),
        Field::Key(key) => (3, Some(key)),
    };
    with_data::<STACK_DATA_LEN, R>(
        |data| {
            data.extend_from_slice(&UPDATE_FIELD);
            data.push(number);
            if let Some(key) = key {
                push_string(data, key);
            }
            push_string(data, value);
            Ok(())
        },
        send,
    )
}

/// Passes `send` the data of `RemoveKey`: whether a missing key is allowed, then the key.
pub(crate) fn with_token_metadata_key_data<R>(
    idempotent: bool,
    key: &str,
    send: impl FnOnce(&[u8]) -> Result<R>,
) -> Result<R> {
    with_data::<STACK_DATA_LEN, R>(
        |data| {
            data.extend_from_slice(&REMOVE_KEY);
            data.push(u8::from(idempotent));
            push_string(data, key);
            Ok(())
        },
        send,
    )
}

/// `UpdateAuthority`: the new authority, all zeros for `None`.
pub(crate) fn token_metadata_authority_data(new_authority: Option<&Address>) -> Result<[u8; 40]> {
    let mut data = [0u8; 40];
    data[..8].copy_from_slice(&UPDATE_AUTHORITY);
    data[8..40].copy_from_slice(&optional_address(new_authority)?);
    Ok(data)
}

/// `Emit`: each bound as `0`, or `1` and the value, with the number of bytes used.
pub(crate) fn token_metadata_emit_data(start: Option<u64>, end: Option<u64>) -> ([u8; 26], usize) {
    let mut data = [0u8; 26];
    data[..8].copy_from_slice(&EMIT);
    let mut len = 8;
    for bound in [start, end] {
        if let Some(value) = bound {
            data[len] = 1;
            data[len + 1..len + 9].copy_from_slice(&value.to_le_bytes());
            len += 9;
        } else {
            len += 1;
        }
    }
    (data, len)
}

#[derive(Clone, Copy)]
pub struct TokenMetadataInitializeParams<'a> {
    pub name: &'a str,
    pub symbol: &'a str,
    pub uri: &'a str,
}

impl TokenMetadataInitializeParams<'_> {
    /// The bytes of the three texts together.
    #[inline(always)]
    pub(crate) fn text_len(&self) -> usize {
        // Each length is that of a slice in memory, so the sum cannot wrap.
        self.name
            .len()
            .wrapping_add(self.symbol.len())
            .wrapping_add(self.uri.len())
    }

    /// The length of the data of `Initialize`.
    #[inline(always)]
    pub(crate) fn setup_len(&self) -> usize {
        TOKEN_METADATA_SETUP_FIXED_LEN.wrapping_add(self.text_len())
    }
}

/// The data of `Initialize` without the texts: the discriminator and three lengths.
pub(crate) const TOKEN_METADATA_SETUP_FIXED_LEN: usize = 8 + 3 * 4;

#[inline(never)]
pub(crate) fn initialize_token_metadata_signed(
    program: CpiHandle<'_>,
    metadata: CpiHandleMut<'_>,
    update_authority: CpiHandle<'_>,
    mint: CpiHandle<'_>,
    mint_authority: CpiHandle<'_>,
    params: TokenMetadataInitializeParams<'_>,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    with_token_metadata_setup_data(params, |data| {
        send_as(
            program,
            [metadata.into(), update_authority, mint, mint_authority],
            TOKEN_METADATA_ROLES,
            data,
            signer_seeds,
        )
    })
}

#[inline(never)]
fn update_token_metadata_field_signed(
    program: CpiHandle<'_>,
    metadata: CpiHandleMut<'_>,
    update_authority: CpiHandle<'_>,
    field: Field<'_>,
    value: &str,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    with_token_metadata_field_data(field, value, |data| {
        send_as(
            program,
            [metadata.into(), update_authority],
            AUTHORIZED,
            data,
            signer_seeds,
        )
    })
}

#[inline(never)]
fn remove_token_metadata_key_signed(
    program: CpiHandle<'_>,
    metadata: CpiHandleMut<'_>,
    update_authority: CpiHandle<'_>,
    key: &str,
    idempotent: bool,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    with_token_metadata_key_data(idempotent, key, |data| {
        send_as(
            program,
            [metadata.into(), update_authority],
            AUTHORIZED,
            data,
            signer_seeds,
        )
    })
}

#[inline(never)]
pub(crate) fn update_token_metadata_authority_signed(
    program: CpiHandle<'_>,
    metadata: CpiHandleMut<'_>,
    current_authority: CpiHandle<'_>,
    new_authority: Option<&Address>,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    let data = token_metadata_authority_data(new_authority)?;
    send_as(
        program,
        [metadata.into(), current_authority],
        AUTHORIZED,
        &data,
        signer_seeds,
    )
}

/// Returns `TokenMetadata` as return data. No signer is needed.
#[inline(never)]
fn emit_token_metadata(
    program: CpiHandle<'_>,
    metadata: CpiHandle<'_>,
    start: Option<u64>,
    end: Option<u64>,
) -> Result<()> {
    let (data, len) = token_metadata_emit_data(start, end);
    send_as(
        program,
        [metadata],
        TOKEN_METADATA_EMIT_ROLES,
        &data[..len],
        &[],
    )
}

pub trait TokenMetadataCpi: Token2022Program {
    /// Initializes `TokenMetadata` on a rent-exempt account, after `initialize_mint`.
    fn initialize_token_metadata(
        &self,
        metadata: CpiHandleMut<'_>,
        update_authority: CpiHandle<'_>,
        mint: CpiHandle<'_>,
        mint_authority: CpiHandle<'_>,
        params: TokenMetadataInitializeParams<'_>,
    ) -> Result<()> {
        self.initialize_token_metadata_signed(
            metadata,
            update_authority,
            mint,
            mint_authority,
            params,
            &[],
        )
    }

    fn initialize_token_metadata_signed(
        &self,
        metadata: CpiHandleMut<'_>,
        update_authority: CpiHandle<'_>,
        mint: CpiHandle<'_>,
        mint_authority: CpiHandle<'_>,
        params: TokenMetadataInitializeParams<'_>,
        signer_seeds: &[CpiSigner<'_, '_>],
    ) -> Result<()> {
        initialize_token_metadata_signed(
            self.token_2022_handle()?,
            metadata,
            update_authority,
            mint,
            mint_authority,
            params,
            signer_seeds,
        )
    }

    /// Sets or replaces a base field or `Field::Key` entry.
    fn update_token_metadata_field(
        &self,
        metadata: CpiHandleMut<'_>,
        update_authority: CpiHandle<'_>,
        field: Field<'_>,
        value: &str,
    ) -> Result<()> {
        self.update_token_metadata_field_signed(metadata, update_authority, field, value, &[])
    }

    fn update_token_metadata_field_signed(
        &self,
        metadata: CpiHandleMut<'_>,
        update_authority: CpiHandle<'_>,
        field: Field<'_>,
        value: &str,
        signer_seeds: &[CpiSigner<'_, '_>],
    ) -> Result<()> {
        update_token_metadata_field_signed(
            self.token_2022_handle()?,
            metadata,
            update_authority,
            field,
            value,
            signer_seeds,
        )
    }

    /// Removes an additional key; a missing key is an error unless `idempotent`.
    fn remove_token_metadata_key(
        &self,
        metadata: CpiHandleMut<'_>,
        update_authority: CpiHandle<'_>,
        key: &str,
        idempotent: bool,
    ) -> Result<()> {
        self.remove_token_metadata_key_signed(metadata, update_authority, key, idempotent, &[])
    }

    fn remove_token_metadata_key_signed(
        &self,
        metadata: CpiHandleMut<'_>,
        update_authority: CpiHandle<'_>,
        key: &str,
        idempotent: bool,
        signer_seeds: &[CpiSigner<'_, '_>],
    ) -> Result<()> {
        remove_token_metadata_key_signed(
            self.token_2022_handle()?,
            metadata,
            update_authority,
            key,
            idempotent,
            signer_seeds,
        )
    }

    /// Changes the update authority; `None` removes it permanently.
    fn update_token_metadata_authority(
        &self,
        metadata: CpiHandleMut<'_>,
        current_authority: CpiHandle<'_>,
        new_authority: Option<&Address>,
    ) -> Result<()> {
        self.update_token_metadata_authority_signed(metadata, current_authority, new_authority, &[])
    }

    fn update_token_metadata_authority_signed(
        &self,
        metadata: CpiHandleMut<'_>,
        current_authority: CpiHandle<'_>,
        new_authority: Option<&Address>,
        signer_seeds: &[CpiSigner<'_, '_>],
    ) -> Result<()> {
        update_token_metadata_authority_signed(
            self.token_2022_handle()?,
            metadata,
            current_authority,
            new_authority,
            signer_seeds,
        )
    }

    /// Emits the metadata as return data, optionally sliced to `[start, end)`.
    fn emit_token_metadata(
        &self,
        metadata: CpiHandle<'_>,
        start: Option<u64>,
        end: Option<u64>,
    ) -> Result<()> {
        emit_token_metadata(self.token_2022_handle()?, metadata, start, end)
    }
}

impl<P: Token2022Program> TokenMetadataCpi for P {}
