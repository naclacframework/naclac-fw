//! `NonTransferable` (mint) and `NonTransferableAccount` (token-account) zero-byte markers, plus
//! the mint's initialize CPI. Token-2022 attaches `NonTransferableAccount` automatically.

#[cfg(not(feature = "pinocchio"))]
use crate::prelude::vec;
#[cfg(not(feature = "pinocchio"))]
use crate::wrappers::ToAddress;
use {
    super::{Extension, Token2022Program},
    crate::prelude::{CpiHandle, CpiHandleMut, Pod, Result, Zeroable},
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

/// Discriminant `32` (`InitializeNonTransferableMint`), no payload.
#[inline(never)]
fn initialize_non_transferable_mint(program: CpiHandle<'_>, mint: CpiHandleMut<'_>) -> Result<()> {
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
        crate::cpi::invoke_signed(&ix, &accounts, &[])
    }

    #[cfg(feature = "pinocchio")]
    {
        let ix = ::pinocchio_token_2022::instructions::InitializeNonTransferableMint {
            mint: &mint.info.view,
            token_program: program.info.view.address(),
        };
        ix.invoke()
    }
}

pub trait NonTransferableCpi: Token2022Program {
    /// Initializes `NonTransferable` on a mint; call before `initialize_mint`.
    fn initialize_non_transferable_mint(&self, mint: CpiHandleMut<'_>) -> Result<()> {
        initialize_non_transferable_mint(self.token_2022_handle()?, mint)
    }
}

impl<P: Token2022Program> NonTransferableCpi for P {}
