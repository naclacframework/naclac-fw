//! `GroupPointer` mint extension and its initialize/update CPIs.

#[cfg(not(feature = "pinocchio"))]
use crate::prelude::vec;
#[cfg(not(feature = "pinocchio"))]
use crate::wrappers::ToAddress;
use {
    super::{read_optional_address, Extension},
    crate::prelude::{Address, CpiHandle, CpiHandleMut, CpiSigner, Pod, Result, Zeroable},
};

/// Raw 64-byte `GroupPointer` extension: `[authority: 32, group_address: 32]`.
#[repr(transparent)]
#[derive(Copy, Clone)]
pub struct GroupPointer(pub [u8; 64]);

unsafe impl Pod for GroupPointer {}
unsafe impl Zeroable for GroupPointer {}
impl Extension for GroupPointer {
    const TYPE: u16 = 20; // ExtensionType::GroupPointer
    const ACCOUNT_TYPE: u8 = 1; // AccountType::Mint
}

impl GroupPointer {
    pub fn authority(&self) -> Option<Address> {
        read_optional_address(&self.0, 0)
    }
    pub fn group_address(&self) -> Option<Address> {
        read_optional_address(&self.0, 32)
    }
}

/// Initializes `GroupPointer` (`[40, 0, authority, group_address]`) before `initialize_mint`.
pub fn initialize_group_pointer(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    authority: Option<&Address>,
    group_address: Option<&Address>,
) -> Result<()> {
    initialize_group_pointer_signed(program, mint, authority, group_address, &[])
}

#[inline(never)]
pub fn initialize_group_pointer_signed(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    authority: Option<&Address>,
    group_address: Option<&Address>,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    super::validate_token_2022_program(&program)?;
    #[cfg(not(feature = "pinocchio"))]
    {
        let mut data = vec![40u8, 0u8];
        data.extend_from_slice(authority.map(|a| a.as_ref()).unwrap_or(&[0u8; 32]));
        data.extend_from_slice(group_address.map(|a| a.as_ref()).unwrap_or(&[0u8; 32]));

        let ix = solana_instruction::Instruction {
            program_id: program.address(),
            accounts: vec![solana_instruction::AccountMeta::new(
                mint.info.address(),
                false,
            )],
            data,
        };
        let accounts = [CpiHandle::from(mint), program];
        crate::cpi::invoke_signed(&ix, &accounts, signer_seeds)
    }

    #[cfg(feature = "pinocchio")]
    {
        let _ = signer_seeds;
        let ix = ::pinocchio_token_2022::instructions::group_pointer::Initialize {
            mint: &mint.info.view,
            authority: authority.map(|a| a.as_address()),
            group_address: group_address.map(|a| a.as_address()),
            token_program: program.info.view.address(),
        };
        ix.invoke()
    }
}

/// Updates `GroupPointer` (`[40, 1, group_address]`), signed by pointer authority.
pub fn update_group_pointer(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    authority: CpiHandle<'_>,
    group_address: Option<&Address>,
) -> Result<()> {
    update_group_pointer_signed(program, mint, authority, group_address, &[])
}

#[inline(never)]
pub fn update_group_pointer_signed(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    authority: CpiHandle<'_>,
    group_address: Option<&Address>,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    super::validate_token_2022_program(&program)?;
    #[cfg(not(feature = "pinocchio"))]
    {
        let mut data = vec![40u8, 1u8];
        data.extend_from_slice(group_address.map(|a| a.as_ref()).unwrap_or(&[0u8; 32]));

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
        data[0] = 40;
        data[1] = 1;
        data[2..34].copy_from_slice(group_address.map(|a| a.as_ref()).unwrap_or(&[0u8; 32]));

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
