//! `ImmutableOwner` token-account extension and its initialize CPI.

#[cfg(not(feature = "pinocchio"))]
use crate::prelude::vec;
#[cfg(not(feature = "pinocchio"))]
use crate::wrappers::ToAddress;
use {
    super::Extension,
    crate::prelude::{CpiHandle, CpiHandleMut, CpiSigner, Pod, Result, Zeroable},
};

/// Zero-byte `ImmutableOwner` marker preventing owner reassignment via `SetAuthority`.
#[repr(transparent)]
#[derive(Copy, Clone)]
pub struct ImmutableOwner;

unsafe impl Pod for ImmutableOwner {}
unsafe impl Zeroable for ImmutableOwner {}
impl Extension for ImmutableOwner {
    const TYPE: u16 = 7; // ExtensionType::ImmutableOwner
    const ACCOUNT_TYPE: u8 = 2; // AccountType::Account
}

/// Initializes `ImmutableOwner` (discriminant `[22]`); call before `initialize_account`.
pub fn initialize_immutable_owner(program: CpiHandle<'_>, account: CpiHandleMut<'_>) -> Result<()> {
    initialize_immutable_owner_signed(program, account, &[])
}

#[inline(never)]
pub fn initialize_immutable_owner_signed(
    program: CpiHandle<'_>,
    account: CpiHandleMut<'_>,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    super::validate_token_2022_program(&program)?;
    #[cfg(not(feature = "pinocchio"))]
    {
        let ix = solana_instruction::Instruction {
            program_id: program.address(),
            accounts: vec![solana_instruction::AccountMeta::new(
                account.info.address(),
                false,
            )],
            data: vec![22u8],
        };
        let accounts = [CpiHandle::from(account), program];
        crate::cpi::invoke_signed(&ix, &accounts, signer_seeds)
    }

    #[cfg(feature = "pinocchio")]
    {
        let _ = signer_seeds;
        let ix = ::pinocchio_token_2022::instructions::InitializeImmutableOwner {
            account: &account.info.view,
            token_program: program.info.view.address(),
        };
        ix.invoke()
    }
}
