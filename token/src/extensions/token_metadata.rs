//! CPI wrappers for `spl-token-metadata-interface` (`Initialize`, `UpdateField`, `RemoveKey`,
//! `UpdateAuthority`, `Emit`). `UpdateField` and `RemoveKey` resize the metadata account in
//! place without a payer, so it must be pre-funded for rent exemption at its maximum size.

pub use spl_token_metadata_interface::state::Field;
use {
    super::{
        instruction::{optional_address, send_as, AUTHORIZED},
        Token2022Program,
    },
    crate::{
        prelude::{Address, CpiHandle, CpiHandleMut, CpiSigner, Result, String},
        token::invoke::Role,
    },
    spl_discriminator::SplDiscriminate,
    spl_token_metadata_interface::instruction::{
        Emit, Initialize, RemoveKey, UpdateAuthority, UpdateField,
    },
};

/// The roles of `[metadata, update authority, mint, mint authority]`.
pub(crate) const TOKEN_METADATA_ROLES: [Role; 4] = [
    Role::Writable,
    Role::Readonly,
    Role::Readonly,
    Role::ReadonlySigner,
];

/// The roles of `[metadata]` for `Emit`.
pub(crate) const TOKEN_METADATA_EMIT_ROLES: [Role; 1] = [Role::Readonly];

/// Borsh-serializes `data` with its `SPL_DISCRIMINATOR_SLICE` without `TokenMetadataInstruction`'s
/// `.unwrap()`, avoiding `core::fmt` in on-chain binaries. Used for the instructions that carry
/// strings, whose length has no bound.
pub(crate) fn pack_metadata_instruction<T>(data: &T) -> crate::prelude::Vec<u8>
where
    T: borsh::BorshSerialize + SplDiscriminate,
{
    let mut buf = crate::prelude::Vec::from(T::SPL_DISCRIMINATOR_SLICE);
    buf.extend_from_slice(
        &borsh::to_vec(data).unwrap_or_else(|_| panic!("failed to serialize instruction data")),
    );
    buf
}

/// `UpdateAuthority`: the new authority, all zeros for `None`.
pub(crate) fn token_metadata_authority_data(
    new_authority: Option<&Address>,
) -> Result<[u8; 40]> {
    let mut data = [0u8; 40];
    data[..8].copy_from_slice(UpdateAuthority::SPL_DISCRIMINATOR_SLICE);
    data[8..40].copy_from_slice(&optional_address(new_authority)?);
    Ok(data)
}

/// `Emit`: each bound as `0`, or `1` and the value, with the number of bytes used.
pub(crate) fn token_metadata_emit_data(start: Option<u64>, end: Option<u64>) -> ([u8; 26], usize) {
    let mut data = [0u8; 26];
    data[..8].copy_from_slice(Emit::SPL_DISCRIMINATOR_SLICE);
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

pub struct TokenMetadataInitializeParams {
    pub name: String,
    pub symbol: String,
    pub uri: String,
}

#[inline(never)]
fn initialize_token_metadata_signed(
    program: CpiHandle<'_>,
    metadata: CpiHandleMut<'_>,
    update_authority: CpiHandle<'_>,
    mint: CpiHandle<'_>,
    mint_authority: CpiHandle<'_>,
    params: TokenMetadataInitializeParams,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    let TokenMetadataInitializeParams { name, symbol, uri } = params;
    let data = pack_metadata_instruction(&Initialize { name, symbol, uri });
    send_as(
        program,
        [metadata.into(), update_authority, mint, mint_authority],
        TOKEN_METADATA_ROLES,
        &data,
        signer_seeds,
    )
}

#[inline(never)]
fn update_token_metadata_field_signed(
    program: CpiHandle<'_>,
    metadata: CpiHandleMut<'_>,
    update_authority: CpiHandle<'_>,
    field: Field,
    value: String,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    let data = pack_metadata_instruction(&UpdateField { field, value });
    send_as(
        program,
        [metadata.into(), update_authority],
        AUTHORIZED,
        &data,
        signer_seeds,
    )
}

#[inline(never)]
fn remove_token_metadata_key_signed(
    program: CpiHandle<'_>,
    metadata: CpiHandleMut<'_>,
    update_authority: CpiHandle<'_>,
    key: String,
    idempotent: bool,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    let data = pack_metadata_instruction(&RemoveKey { idempotent, key });
    send_as(
        program,
        [metadata.into(), update_authority],
        AUTHORIZED,
        &data,
        signer_seeds,
    )
}

#[inline(never)]
fn update_token_metadata_authority_signed(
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
        params: TokenMetadataInitializeParams,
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
        params: TokenMetadataInitializeParams,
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
        field: Field,
        value: String,
    ) -> Result<()> {
        self.update_token_metadata_field_signed(metadata, update_authority, field, value, &[])
    }

    fn update_token_metadata_field_signed(
        &self,
        metadata: CpiHandleMut<'_>,
        update_authority: CpiHandle<'_>,
        field: Field,
        value: String,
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
        key: String,
        idempotent: bool,
    ) -> Result<()> {
        self.remove_token_metadata_key_signed(metadata, update_authority, key, idempotent, &[])
    }

    fn remove_token_metadata_key_signed(
        &self,
        metadata: CpiHandleMut<'_>,
        update_authority: CpiHandle<'_>,
        key: String,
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
        self.update_token_metadata_authority_signed(
            metadata,
            current_authority,
            new_authority,
            &[],
        )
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
