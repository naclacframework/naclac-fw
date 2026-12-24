//! CPI wrappers for `spl-token-metadata-interface` (`Initialize`, `UpdateField`, `RemoveKey`,
//! `UpdateAuthority`, `Emit`), dispatched via `invoke_interface_instruction` on both runtimes.
//! `UpdateField` and `RemoveKey` resize the metadata account in place without a payer, so it must
//! be pre-funded for rent exemption at its maximum size.

use crate::prelude::{Address, CpiHandle, CpiHandleMut, CpiSigner, Result, String};
pub use spl_token_metadata_interface::state::Field;

/// Borsh-serializes `data` with its `SPL_DISCRIMINATOR_SLICE` without `TokenMetadataInstruction`'s
/// `.unwrap()`, avoiding `core::fmt` in on-chain binaries.
fn pack_metadata_instruction<T>(data: &T) -> crate::prelude::Vec<u8>
where
    T: borsh::BorshSerialize + spl_discriminator::SplDiscriminate,
{
    let mut buf = crate::prelude::Vec::from(T::SPL_DISCRIMINATOR_SLICE);
    buf.extend_from_slice(
        &borsh::to_vec(data).unwrap_or_else(|_| panic!("failed to serialize instruction data")),
    );
    buf
}

pub struct TokenMetadataInitializeParams {
    pub name: String,
    pub symbol: String,
    pub uri: String,
}

/// Initializes `TokenMetadata` on an allocated, rent-exempt account after
/// `initialize_mint(_signed)`.
pub fn initialize_token_metadata(
    program: CpiHandle<'_>,
    metadata: CpiHandleMut<'_>,
    update_authority: CpiHandle<'_>,
    mint: CpiHandle<'_>,
    mint_authority: CpiHandle<'_>,
    params: TokenMetadataInitializeParams,
) -> Result<()> {
    initialize_token_metadata_signed(
        program,
        metadata,
        update_authority,
        mint,
        mint_authority,
        params,
        &[],
    )
}

#[inline(never)]
pub fn initialize_token_metadata_signed(
    program: CpiHandle<'_>,
    metadata: CpiHandleMut<'_>,
    update_authority: CpiHandle<'_>,
    mint: CpiHandle<'_>,
    mint_authority: CpiHandle<'_>,
    params: TokenMetadataInitializeParams,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    super::validate_token_2022_program(&program)?;
    let TokenMetadataInitializeParams { name, symbol, uri } = params;
    let data = spl_token_metadata_interface::instruction::Initialize { name, symbol, uri };
    let ix = solana_instruction::Instruction {
        program_id: super::ix_addr(&program),
        accounts: crate::prelude::vec![
            solana_instruction::AccountMeta::new(super::ix_addr(&metadata.info), false),
            solana_instruction::AccountMeta::new_readonly(super::ix_addr(&update_authority), false),
            solana_instruction::AccountMeta::new_readonly(super::ix_addr(&mint), false),
            solana_instruction::AccountMeta::new_readonly(super::ix_addr(&mint_authority), true),
        ],
        data: pack_metadata_instruction(&data),
    };
    let accounts = [
        CpiHandle::from(metadata),
        update_authority,
        mint,
        mint_authority,
        program,
    ];
    super::invoke_interface_instruction(&ix, &accounts, signer_seeds)
}

/// Sets or replaces a base field or `Field::Key` entry in `TokenMetadata`.
pub fn update_token_metadata_field(
    program: CpiHandle<'_>,
    metadata: CpiHandleMut<'_>,
    update_authority: CpiHandle<'_>,
    field: Field,
    value: String,
) -> Result<()> {
    update_token_metadata_field_signed(program, metadata, update_authority, field, value, &[])
}

#[inline(never)]
pub fn update_token_metadata_field_signed(
    program: CpiHandle<'_>,
    metadata: CpiHandleMut<'_>,
    update_authority: CpiHandle<'_>,
    field: Field,
    value: String,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    super::validate_token_2022_program(&program)?;
    let data = spl_token_metadata_interface::instruction::UpdateField { field, value };
    let ix = solana_instruction::Instruction {
        program_id: super::ix_addr(&program),
        accounts: crate::prelude::vec![
            solana_instruction::AccountMeta::new(super::ix_addr(&metadata.info), false),
            solana_instruction::AccountMeta::new_readonly(super::ix_addr(&update_authority), true),
        ],
        data: pack_metadata_instruction(&data),
    };
    let accounts = [CpiHandle::from(metadata), update_authority, program];
    super::invoke_interface_instruction(&ix, &accounts, signer_seeds)
}

/// Removes a key from `additional_metadata` (errors if absent when `idempotent` is `false`).
pub fn remove_token_metadata_key(
    program: CpiHandle<'_>,
    metadata: CpiHandleMut<'_>,
    update_authority: CpiHandle<'_>,
    key: String,
    idempotent: bool,
) -> Result<()> {
    remove_token_metadata_key_signed(program, metadata, update_authority, key, idempotent, &[])
}

#[inline(never)]
pub fn remove_token_metadata_key_signed(
    program: CpiHandle<'_>,
    metadata: CpiHandleMut<'_>,
    update_authority: CpiHandle<'_>,
    key: String,
    idempotent: bool,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    super::validate_token_2022_program(&program)?;
    let data = spl_token_metadata_interface::instruction::RemoveKey { idempotent, key };
    let ix = solana_instruction::Instruction {
        program_id: super::ix_addr(&program),
        accounts: crate::prelude::vec![
            solana_instruction::AccountMeta::new(super::ix_addr(&metadata.info), false),
            solana_instruction::AccountMeta::new_readonly(super::ix_addr(&update_authority), true),
        ],
        data: pack_metadata_instruction(&data),
    };
    let accounts = [CpiHandle::from(metadata), update_authority, program];
    super::invoke_interface_instruction(&ix, &accounts, signer_seeds)
}

/// Updates `TokenMetadata`'s update authority (`None` removes it permanently).
pub fn update_token_metadata_authority(
    program: CpiHandle<'_>,
    metadata: CpiHandleMut<'_>,
    current_authority: CpiHandle<'_>,
    new_authority: Option<&Address>,
) -> Result<()> {
    update_token_metadata_authority_signed(program, metadata, current_authority, new_authority, &[])
}

#[inline(never)]
pub fn update_token_metadata_authority_signed(
    program: CpiHandle<'_>,
    metadata: CpiHandleMut<'_>,
    current_authority: CpiHandle<'_>,
    new_authority: Option<&Address>,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    super::validate_token_2022_program(&program)?;
    let new_authority = solana_nullable::MaybeNull::try_from(new_authority.map(super::ix_addr_ref))
        .map_err(|_| crate::prelude::NaclacError::InvalidAccountDiscriminator)?;
    let data = spl_token_metadata_interface::instruction::UpdateAuthority { new_authority };
    let ix = solana_instruction::Instruction {
        program_id: super::ix_addr(&program),
        accounts: crate::prelude::vec![
            solana_instruction::AccountMeta::new(super::ix_addr(&metadata.info), false),
            solana_instruction::AccountMeta::new_readonly(super::ix_addr(&current_authority), true),
        ],
        data: pack_metadata_instruction(&data),
    };
    let accounts = [CpiHandle::from(metadata), current_authority, program];
    super::invoke_interface_instruction(&ix, &accounts, signer_seeds)
}

/// Emits `TokenMetadata` as return data, optionally sliced to `[start, end)`. No signer needed.
pub fn emit_token_metadata(
    program: CpiHandle<'_>,
    metadata: CpiHandle<'_>,
    start: Option<u64>,
    end: Option<u64>,
) -> Result<()> {
    super::validate_token_2022_program(&program)?;
    let data = spl_token_metadata_interface::instruction::Emit { start, end };
    let ix = solana_instruction::Instruction {
        program_id: super::ix_addr(&program),
        accounts: crate::prelude::vec![solana_instruction::AccountMeta::new_readonly(
            super::ix_addr(&metadata),
            false
        )],
        data: pack_metadata_instruction(&data),
    };
    let accounts = [metadata, program];
    super::invoke_interface_instruction(&ix, &accounts, &[])
}
