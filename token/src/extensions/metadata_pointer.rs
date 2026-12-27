//! `MetadataPointer` mint extension and its initialize/update CPIs.

#[cfg(not(feature = "pinocchio"))]
use crate::prelude::vec;
#[cfg(not(feature = "pinocchio"))]
use crate::wrappers::ToAddress;
use {
    super::{read_optional_address, Extension, Token2022Program},
    crate::prelude::{Address, CpiHandle, CpiHandleMut, CpiSigner, Pod, Result, Zeroable},
};

/// Raw 64-byte `MetadataPointer` extension: `[authority: 32, metadata_address: 32]`.
#[repr(transparent)]
#[derive(Copy, Clone)]
pub struct MetadataPointer(pub [u8; 64]);

unsafe impl Pod for MetadataPointer {}
unsafe impl Zeroable for MetadataPointer {}
impl Extension for MetadataPointer {
    const TYPE: u16 = 18; // ExtensionType::MetadataPointer
    const ACCOUNT_TYPE: u8 = 1; // AccountType::Mint
}

impl MetadataPointer {
    pub fn authority(&self) -> Option<Address> {
        read_optional_address(&self.0, 0)
    }
    pub fn metadata_address(&self) -> Option<Address> {
        read_optional_address(&self.0, 32)
    }
}

/// `[39, 0, authority, metadata_address]`.
#[inline(never)]
fn initialize_metadata_pointer(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    authority: Option<&Address>,
    metadata_address: Option<&Address>,
) -> Result<()> {
    super::reject_zero_address(authority)?;
    super::reject_zero_address(metadata_address)?;
    #[cfg(not(feature = "pinocchio"))]
    {
        let mut data = vec![39u8, 0u8];
        data.extend_from_slice(authority.map(|a| a.as_ref()).unwrap_or(&[0u8; 32]));
        data.extend_from_slice(metadata_address.map(|a| a.as_ref()).unwrap_or(&[0u8; 32]));

        let ix = solana_instruction::Instruction {
            program_id: program.address(),
            accounts: vec![solana_instruction::AccountMeta::new(
                mint.info.address(),
                false,
            )],
            data,
        };
        let accounts = [CpiHandle::from(mint), program];
        crate::cpi::invoke_signed(&ix, &accounts, &[])
    }

    #[cfg(feature = "pinocchio")]
    {
        let ix = ::pinocchio_token_2022::instructions::metadata_pointer::Initialize {
            mint: &mint.info.view,
            authority: authority.map(|a| a.as_address()),
            metadata_address: metadata_address.map(|a| a.as_address()),
            token_program: program.info.view.address(),
        };
        ix.invoke()
    }
}

/// Updates `MetadataPointer` (`[39, 1, metadata_address]`), signed by pointer authority.
fn update_metadata_pointer(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    authority: CpiHandle<'_>,
    metadata_address: Option<&Address>,
) -> Result<()> {
    update_metadata_pointer_signed(program, mint, authority, metadata_address, &[])
}

#[inline(never)]
fn update_metadata_pointer_signed(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    authority: CpiHandle<'_>,
    metadata_address: Option<&Address>,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    super::reject_zero_address(metadata_address)?;
    #[cfg(not(feature = "pinocchio"))]
    {
        let mut data = vec![39u8, 1u8];
        data.extend_from_slice(metadata_address.map(|a| a.as_ref()).unwrap_or(&[0u8; 32]));

        let ix = solana_instruction::Instruction {
            program_id: program.address(),
            accounts: vec![
                solana_instruction::AccountMeta::new(mint.info.address(), false),
                solana_instruction::AccountMeta::new_readonly(authority.info.address(), true),
            ],
            data,
        };
        let accounts = [CpiHandle::from(mint), authority, program];
        crate::cpi::invoke_signed(&ix, &accounts, signer_seeds)
    }

    #[cfg(feature = "pinocchio")]
    {
        let mut data = [0u8; 34];
        data[0] = 39;
        data[1] = 1;
        data[2..34].copy_from_slice(metadata_address.map(|a| a.as_ref()).unwrap_or(&[0u8; 32]));

        let mint_handle: CpiHandle<'_> = CpiHandle::from(mint);
        let ix_accounts = [
            ::pinocchio::instruction::InstructionAccount::writable(mint_handle.info.view.address()),
            ::pinocchio::instruction::InstructionAccount::readonly_signer(
                authority.info.view.address(),
            ),
        ];
        let instruction = ::pinocchio::instruction::InstructionView {
            program_id: program.info.view.address(),
            accounts: &ix_accounts,
            data: &data,
        };
        let handles = [mint_handle, authority];
        crate::cpi::invoke_signed_pinocchio_handles(&instruction, &handles, signer_seeds)
    }
}

pub trait MetadataPointerCpi: Token2022Program {
    /// Initializes `MetadataPointer` on a mint; call before `initialize_mint`.
    fn initialize_metadata_pointer(
        &self,
        mint: CpiHandleMut<'_>,
        authority: Option<&Address>,
        metadata_address: Option<&Address>,
    ) -> Result<()> {
        initialize_metadata_pointer(self.token_2022_handle()?, mint, authority, metadata_address)
    }

    /// Changes the metadata address, signed by the pointer authority.
    fn update_metadata_pointer(
        &self,
        mint: CpiHandleMut<'_>,
        authority: CpiHandle<'_>,
        metadata_address: Option<&Address>,
    ) -> Result<()> {
        update_metadata_pointer(self.token_2022_handle()?, mint, authority, metadata_address)
    }

    fn update_metadata_pointer_signed(
        &self,
        mint: CpiHandleMut<'_>,
        authority: CpiHandle<'_>,
        metadata_address: Option<&Address>,
        signer_seeds: &[CpiSigner<'_, '_>],
    ) -> Result<()> {
        update_metadata_pointer_signed(
            self.token_2022_handle()?,
            mint,
            authority,
            metadata_address,
            signer_seeds,
        )
    }
}

impl<P: Token2022Program> MetadataPointerCpi for P {}
