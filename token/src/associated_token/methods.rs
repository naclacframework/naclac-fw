//! `AssociatedTokenCpi`, the Associated Token Program's instructions as methods on its program
//! account, and the accounts they take.

use {
    super::cpi::{
        create, create_idempotent, create_idempotent_signed,
        create_idempotent_with_extra_accounts_signed, create_signed, AtaCpiAccounts,
    },
    crate::{
        prelude::{CpiHandle, CpiSigner, NaclacError, Result},
        wrappers::{ToAddress, ToCpiHandle, ToCpiHandleMut},
    },
};

#[derive(Debug)]
pub struct CreateAtaAccounts<'a, A, B, C, D, E, F> {
    pub payer: &'a mut A,
    pub associated_token: &'a mut B,
    pub authority: &'a C,
    pub mint: &'a D,
    pub system_program: &'a E,
    pub token_program: &'a F,
}

impl<'a, A, B, C, D, E, F> CreateAtaAccounts<'a, A, B, C, D, E, F>
where
    A: ToCpiHandleMut<'a>,
    B: ToCpiHandleMut<'a>,
    C: ToCpiHandle<'a>,
    D: ToCpiHandle<'a>,
    E: ToCpiHandle<'a>,
    F: ToCpiHandle<'a>,
{
    /// The CPI handles, once the system and token programs are verified: the bundle's types
    /// prove neither.
    fn checked_handles(self) -> Result<AtaCpiAccounts<'a>> {
        let Self {
            payer,
            associated_token,
            authority,
            mint,
            system_program,
            token_program,
        } = self;
        let system_program = system_program.to_cpi_handle();
        let token_program = token_program.to_cpi_handle();
        if system_program.address() != crate::prelude::SYSTEM_PROGRAM_ID {
            return Err(NaclacError::ProgramIdMismatch.into());
        }
        let token_program_id = token_program.address();
        if token_program_id != crate::prelude::TOKEN_PROGRAM_ID
            && token_program_id != crate::prelude::TOKEN_2022_PROGRAM_ID
        {
            return Err(NaclacError::ProgramIdMismatch.into());
        }
        Ok(AtaCpiAccounts {
            payer: payer.to_cpi_handle_mut(),
            associated_token: associated_token.to_cpi_handle_mut(),
            authority: authority.to_cpi_handle(),
            mint: mint.to_cpi_handle(),
            system_program,
            token_program,
        })
    }
}

/// The Associated Token Program's instructions as methods on its program account.
pub trait AssociatedTokenCpi {
    fn create<'a, A, B, C, D, E, F>(
        &self,
        accounts: CreateAtaAccounts<'a, A, B, C, D, E, F>,
    ) -> Result<()>
    where
        A: ToCpiHandleMut<'a>,
        B: ToCpiHandleMut<'a>,
        C: ToCpiHandle<'a>,
        D: ToCpiHandle<'a>,
        E: ToCpiHandle<'a>,
        F: ToCpiHandle<'a>;

    fn create_signed<'a, A, B, C, D, E, F>(
        &self,
        accounts: CreateAtaAccounts<'a, A, B, C, D, E, F>,
        signer_seeds: &[CpiSigner<'_, '_>],
    ) -> Result<()>
    where
        A: ToCpiHandleMut<'a>,
        B: ToCpiHandleMut<'a>,
        C: ToCpiHandle<'a>,
        D: ToCpiHandle<'a>,
        E: ToCpiHandle<'a>,
        F: ToCpiHandle<'a>;

    /// Like `create`, but succeeds without doing anything if the account already exists.
    fn create_idempotent<'a, A, B, C, D, E, F>(
        &self,
        accounts: CreateAtaAccounts<'a, A, B, C, D, E, F>,
    ) -> Result<()>
    where
        A: ToCpiHandleMut<'a>,
        B: ToCpiHandleMut<'a>,
        C: ToCpiHandle<'a>,
        D: ToCpiHandle<'a>,
        E: ToCpiHandle<'a>,
        F: ToCpiHandle<'a>;

    fn create_idempotent_signed<'a, A, B, C, D, E, F>(
        &self,
        accounts: CreateAtaAccounts<'a, A, B, C, D, E, F>,
        signer_seeds: &[CpiSigner<'_, '_>],
    ) -> Result<()>
    where
        A: ToCpiHandleMut<'a>,
        B: ToCpiHandleMut<'a>,
        C: ToCpiHandle<'a>,
        D: ToCpiHandle<'a>,
        E: ToCpiHandle<'a>,
        F: ToCpiHandle<'a>;

    /// Like `create_idempotent_signed`, appending at most [`MAX_ATA_CREATE_EXTRA_ACCOUNTS`]
    /// `extra_accounts`, so the runtime reconciles raw lamport writes made to them or to
    /// `payer` before this call.
    fn create_idempotent_with_extra_accounts_signed<'a, A, B, C, D, E, F>(
        &self,
        accounts: CreateAtaAccounts<'a, A, B, C, D, E, F>,
        extra_accounts: &[CpiHandle<'_>],
        signer_seeds: &[CpiSigner<'_, '_>],
    ) -> Result<()>
    where
        A: ToCpiHandleMut<'a>,
        B: ToCpiHandleMut<'a>,
        C: ToCpiHandle<'a>,
        D: ToCpiHandle<'a>,
        E: ToCpiHandle<'a>,
        F: ToCpiHandle<'a>;
}

impl AssociatedTokenCpi for crate::wrappers::Program<crate::wrappers::AssociatedToken> {
    fn create<'a, A, B, C, D, E, F>(
        &self,
        accounts: CreateAtaAccounts<'a, A, B, C, D, E, F>,
    ) -> Result<()>
    where
        A: ToCpiHandleMut<'a>,
        B: ToCpiHandleMut<'a>,
        C: ToCpiHandle<'a>,
        D: ToCpiHandle<'a>,
        E: ToCpiHandle<'a>,
        F: ToCpiHandle<'a>,
    {
        create(self.to_cpi_handle(), accounts.checked_handles()?)
    }

    fn create_signed<'a, A, B, C, D, E, F>(
        &self,
        accounts: CreateAtaAccounts<'a, A, B, C, D, E, F>,
        signer_seeds: &[CpiSigner<'_, '_>],
    ) -> Result<()>
    where
        A: ToCpiHandleMut<'a>,
        B: ToCpiHandleMut<'a>,
        C: ToCpiHandle<'a>,
        D: ToCpiHandle<'a>,
        E: ToCpiHandle<'a>,
        F: ToCpiHandle<'a>,
    {
        create_signed(
            self.to_cpi_handle(),
            accounts.checked_handles()?,
            signer_seeds,
        )
    }

    fn create_idempotent<'a, A, B, C, D, E, F>(
        &self,
        accounts: CreateAtaAccounts<'a, A, B, C, D, E, F>,
    ) -> Result<()>
    where
        A: ToCpiHandleMut<'a>,
        B: ToCpiHandleMut<'a>,
        C: ToCpiHandle<'a>,
        D: ToCpiHandle<'a>,
        E: ToCpiHandle<'a>,
        F: ToCpiHandle<'a>,
    {
        create_idempotent(self.to_cpi_handle(), accounts.checked_handles()?)
    }

    fn create_idempotent_signed<'a, A, B, C, D, E, F>(
        &self,
        accounts: CreateAtaAccounts<'a, A, B, C, D, E, F>,
        signer_seeds: &[CpiSigner<'_, '_>],
    ) -> Result<()>
    where
        A: ToCpiHandleMut<'a>,
        B: ToCpiHandleMut<'a>,
        C: ToCpiHandle<'a>,
        D: ToCpiHandle<'a>,
        E: ToCpiHandle<'a>,
        F: ToCpiHandle<'a>,
    {
        create_idempotent_signed(
            self.to_cpi_handle(),
            accounts.checked_handles()?,
            signer_seeds,
        )
    }

    fn create_idempotent_with_extra_accounts_signed<'a, A, B, C, D, E, F>(
        &self,
        accounts: CreateAtaAccounts<'a, A, B, C, D, E, F>,
        extra_accounts: &[CpiHandle<'_>],
        signer_seeds: &[CpiSigner<'_, '_>],
    ) -> Result<()>
    where
        A: ToCpiHandleMut<'a>,
        B: ToCpiHandleMut<'a>,
        C: ToCpiHandle<'a>,
        D: ToCpiHandle<'a>,
        E: ToCpiHandle<'a>,
        F: ToCpiHandle<'a>,
    {
        create_idempotent_with_extra_accounts_signed(
            self.to_cpi_handle(),
            accounts.checked_handles()?,
            extra_accounts,
            signer_seeds,
        )
    }
}
