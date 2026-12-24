//! `NonTransferable` (mint) and `NonTransferableAccount` (token-account) zero-byte markers, plus
//! `initialize_non_transferable_mint`. Token-2022 attaches `NonTransferableAccount` automatically.

#[cfg(not(feature = "pinocchio"))]
use crate::prelude::vec;
#[cfg(not(feature = "pinocchio"))]
use crate::wrappers::ToAddress;
use {
    super::Extension,
    crate::prelude::{CpiHandle, CpiHandleMut, CpiSigner, Pod, Result, Zeroable},
};

/// Zero-byte `NonTransferable` mint marker (tokens can only be minted or burned).
#[repr(transparent)]
#[derive(Copy, Clone)]
pub struct NonTransferable;

unsafe impl Pod for NonTransferable {}
unsafe impl Zeroable for NonTransferable {}
impl Extension for NonTransferable {
    const TYPE: u16 = 9; // ExtensionType::NonTransferable
    const ACCOUNT_TYPE: u8 = 1; // AccountType::Mint
}

/// Zero-byte `NonTransferableAccount` marker attached to accounts of a `NonTransferable` mint.
#[repr(transparent)]
#[derive(Copy, Clone)]
pub struct NonTransferableAccount;

unsafe impl Pod for NonTransferableAccount {}
unsafe impl Zeroable for NonTransferableAccount {}
impl Extension for NonTransferableAccount {
    const TYPE: u16 = 13; // ExtensionType::NonTransferableAccount
    const ACCOUNT_TYPE: u8 = 2; // AccountType::Account
}

/// Initializes `NonTransferable` on a mint. Must be called before `initialize_mint(_signed)`.
/// Wire encoding: discriminant `32` (`InitializeNonTransferableMint`), no payload.
pub fn initialize_non_transferable_mint(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
) -> Result<()> {
    initialize_non_transferable_mint_signed(program, mint, &[])
}

#[inline(never)]
pub fn initialize_non_transferable_mint_signed(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    super::validate_token_2022_program(&program)?;
    #[cfg(not(feature = "pinocchio"))]
    {
        let ix = solana_instruction::Instruction {
            program_id: program.address(),
            accounts: vec![solana_instruction::AccountMeta::new(
                mint.info.address(),
                false,
            )],
            data: vec![32u8],
        };
        let accounts = [CpiHandle::from(mint), program];
        crate::cpi::invoke_signed(&ix, &accounts, signer_seeds)
    }

    #[cfg(feature = "pinocchio")]
    {
        let _ = signer_seeds;
        let ix = ::pinocchio_token_2022::instructions::InitializeNonTransferableMint {
            mint: &mint.info.view,
            token_program: program.info.view.address(),
        };
        ix.invoke()
    }
}
