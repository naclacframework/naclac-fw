//! The account structs of the System Program calls, and the `Program<System>` methods that
//! take them.

use {
    super::{create_account, create_account_signed, transfer, transfer_signed},
    crate::{
        cpi::CpiSigner,
        prelude::{ToCpiHandle, ToCpiHandleMut},
    },
};

#[derive(Debug)]
pub struct SystemTransferAccounts<'a, A, B> {
    pub from: &'a mut A,
    pub to: &'a mut B,
}

#[derive(Debug)]
pub struct CreateAccountAccounts<'a, A, B> {
    pub from: &'a mut A,
    pub to: &'a mut B,
}

impl crate::wrappers::Program<crate::wrappers::System> {
    pub fn transfer<'a, A, B>(
        &self,
        accounts: SystemTransferAccounts<'a, A, B>,
        amount: u64,
    ) -> crate::prelude::Result<()>
    where
        A: ToCpiHandleMut<'a>,
        B: ToCpiHandleMut<'a>,
    {
        let from_h = accounts.from.to_cpi_handle_mut();
        let to_h = accounts.to.to_cpi_handle_mut();
        transfer(from_h, to_h, amount)
    }

    pub fn transfer_signed<'a, A, B>(
        &self,
        accounts: SystemTransferAccounts<'a, A, B>,
        amount: u64,
        signers: &[CpiSigner<'_, '_>],
    ) -> crate::prelude::Result<()>
    where
        A: ToCpiHandleMut<'a>,
        B: ToCpiHandleMut<'a>,
    {
        let from_h = accounts.from.to_cpi_handle_mut();
        let to_h = accounts.to.to_cpi_handle_mut();
        transfer_signed(from_h, to_h, amount, signers)
    }

    pub fn create_account<'a, A, B>(
        &self,
        accounts: CreateAccountAccounts<'a, A, B>,
        lamports: u64,
        space: u64,
        owner: &crate::prelude::Address,
    ) -> crate::prelude::Result<()>
    where
        A: ToCpiHandleMut<'a>,
        B: ToCpiHandleMut<'a>,
    {
        let from_h = accounts.from.to_cpi_handle_mut();
        let to_h = accounts.to.to_cpi_handle_mut();
        let program_h = self.to_cpi_handle();
        create_account(from_h, to_h, program_h, lamports, space, owner)
    }

    pub fn create_account_signed<'a, A, B>(
        &self,
        accounts: CreateAccountAccounts<'a, A, B>,
        lamports: u64,
        space: u64,
        owner: &crate::prelude::Address,
        signers: &[CpiSigner<'_, '_>],
    ) -> crate::prelude::Result<()>
    where
        A: ToCpiHandleMut<'a>,
        B: ToCpiHandleMut<'a>,
    {
        let from_h = accounts.from.to_cpi_handle_mut();
        let to_h = accounts.to.to_cpi_handle_mut();
        let program_h = self.to_cpi_handle();
        create_account_signed(from_h, to_h, program_h, lamports, space, owner, signers)
    }
}
