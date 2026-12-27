//! `ImmutableOwner` token-account extension and its initialize CPI.

#[cfg(not(feature = "pinocchio"))]
use crate::prelude::vec;
#[cfg(not(feature = "pinocchio"))]
use crate::wrappers::ToAddress;
use {
    super::{Extension, Token2022Program},
    crate::prelude::{CpiHandle, CpiHandleMut, Pod, Result, Zeroable},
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

/// Discriminant `[22]`.
#[inline(never)]
fn initialize_immutable_owner(program: CpiHandle<'_>, account: CpiHandleMut<'_>) -> Result<()> {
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
        crate::cpi::invoke_signed(&ix, &accounts, &[])
    }

    #[cfg(feature = "pinocchio")]
    {
        let ix = ::pinocchio_token_2022::instructions::InitializeImmutableOwner {
            account: &account.info.view,
            token_program: program.info.view.address(),
        };
        ix.invoke()
    }
}

pub trait ImmutableOwnerCpi: Token2022Program {
    /// Initializes `ImmutableOwner`; call before `initialize_account`.
    fn initialize_immutable_owner(&self, account: CpiHandleMut<'_>) -> Result<()> {
        initialize_immutable_owner(self.token_2022_handle()?, account)
    }
}

impl<P: Token2022Program> ImmutableOwnerCpi for P {}
