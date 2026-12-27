//! Dual-backend Associated Token Program CPI helpers and address-derivation checks.

use crate::{
    prelude::{
        derive_program_address, find_bump_for_address, matches_program_address, Address, CpiHandle,
        CpiHandleMut, CpiSigner, NaclacError, Result,
    },
    wrappers::{ToAddress, ToCpiHandle, ToCpiHandleMut},
};

/// Derives the ATA address for `(authority, token_program, mint)` at `bump`.
pub fn derive_ata_address(
    authority: &Address,
    token_program: &Address,
    mint: &Address,
    bump: u8,
) -> Address {
    derive_program_address(
        &[authority.as_ref(), token_program.as_ref(), mint.as_ref()],
        bump,
        &crate::prelude::ASSOCIATED_TOKEN_PROGRAM_ID,
    )
}

/// Verifies that `actual` is the ATA for `(authority, token_program, mint)` at `bump`.
pub fn check_associated_token_address(
    actual: &Address,
    authority: &Address,
    token_program: &Address,
    mint: &Address,
    bump: u8,
) -> core::result::Result<(), NaclacError> {
    if !matches_program_address(
        &[authority.as_ref(), token_program.as_ref(), mint.as_ref()],
        bump,
        &crate::prelude::ASSOCIATED_TOKEN_PROGRAM_ID,
        actual,
    ) {
        return Err(NaclacError::ConstraintSeeds);
    }
    Ok(())
}

/// Finds the ATA bump for `actual`; `actual`'s owner must already be verified as a token program.
pub fn find_associated_token_bump(
    actual: &Address,
    authority: &Address,
    token_program: &Address,
    mint: &Address,
) -> Option<u8> {
    find_bump_for_address(
        &[authority.as_ref(), token_program.as_ref(), mint.as_ref()],
        &crate::prelude::ASSOCIATED_TOKEN_PROGRAM_ID,
        actual,
    )
}

/// CPI account handles for `Create` / `CreateIdempotent`. The functions taking them check none
/// of the programs, so their callers have to.
pub(crate) struct AtaCpiAccounts<'a> {
    pub payer: CpiHandleMut<'a>,
    pub associated_token: CpiHandleMut<'a>,
    pub authority: CpiHandle<'a>,
    pub mint: CpiHandle<'a>,
    pub system_program: CpiHandle<'a>,
    pub token_program: CpiHandle<'a>,
}

pub(crate) fn create(program: CpiHandle<'_>, accounts: AtaCpiAccounts<'_>) -> Result<()> {
    create_signed(program, accounts, &[])
}

#[inline(never)]
pub(crate) fn create_signed(
    program: CpiHandle<'_>,
    accounts: AtaCpiAccounts<'_>,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    let AtaCpiAccounts {
        payer,
        associated_token,
        authority,
        mint,
        system_program,
        token_program,
    } = accounts;

    #[cfg(not(feature = "pinocchio"))]
    {
        let ix = spl_associated_token_account::instruction::create_associated_token_account(
            payer.info.key,
            authority.info.key,
            mint.info.key,
            token_program.info.key,
        );

        let accounts_array = [
            CpiHandle::from(payer),
            CpiHandle::from(associated_token),
            authority,
            mint,
            system_program,
            token_program,
            program,
        ];
        crate::cpi::invoke_signed(&ix, &accounts_array, signer_seeds)
    }

    #[cfg(feature = "pinocchio")]
    {
        let handles = [
            CpiHandle::from(payer),
            CpiHandle::from(associated_token),
            authority,
            mint,
            system_program,
            token_program,
        ];
        invoke_create(&program, &handles, CREATE, signer_seeds)
    }
}

/// Like [`create`], but succeeds as a no-op if the ATA already exists (`CreateIdempotent`).
pub(crate) fn create_idempotent(
    program: CpiHandle<'_>,
    accounts: AtaCpiAccounts<'_>,
) -> Result<()> {
    create_idempotent_signed(program, accounts, &[])
}

#[inline(never)]
pub(crate) fn create_idempotent_signed(
    program: CpiHandle<'_>,
    accounts: AtaCpiAccounts<'_>,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    let AtaCpiAccounts {
        payer,
        associated_token,
        authority,
        mint,
        system_program,
        token_program,
    } = accounts;

    #[cfg(not(feature = "pinocchio"))]
    {
        let ix =
            spl_associated_token_account::instruction::create_associated_token_account_idempotent(
                payer.info.key,
                authority.info.key,
                mint.info.key,
                token_program.info.key,
            );

        let accounts_array = [
            CpiHandle::from(payer),
            CpiHandle::from(associated_token),
            authority,
            mint,
            system_program,
            token_program,
            program,
        ];
        crate::cpi::invoke_signed(&ix, &accounts_array, signer_seeds)
    }

    #[cfg(feature = "pinocchio")]
    {
        let handles = [
            CpiHandle::from(payer),
            CpiHandle::from(associated_token),
            authority,
            mint,
            system_program,
            token_program,
        ];
        invoke_create(&program, &handles, CREATE_IDEMPOTENT, signer_seeds)
    }
}

pub const MAX_ATA_CREATE_EXTRA_ACCOUNTS: usize = 4;

/// Like `create_idempotent_signed`, appending `extra_accounts` so the runtime reconciles prior
/// raw lamport writes touching `payer` or its funding source during this CPI.
pub(crate) fn create_idempotent_with_extra_accounts_signed(
    program: CpiHandle<'_>,
    accounts: AtaCpiAccounts<'_>,
    extra_accounts: &[CpiHandle<'_>],
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    if extra_accounts.len() > MAX_ATA_CREATE_EXTRA_ACCOUNTS {
        return Err(NaclacError::TooManyExtraAccounts.into());
    }

    let AtaCpiAccounts {
        payer,
        associated_token,
        authority,
        mint,
        system_program,
        token_program,
    } = accounts;

    #[cfg(not(feature = "pinocchio"))]
    {
        let mut ix =
            spl_associated_token_account::instruction::create_associated_token_account_idempotent(
                payer.info.key,
                authority.info.key,
                mint.info.key,
                token_program.info.key,
            );
        ix.accounts.extend(
            extra_accounts
                .iter()
                .map(|extra| solana_instruction::AccountMeta::new(extra.address(), false)),
        );

        let extra_len = extra_accounts.len();
        let payer_handle: CpiHandle<'_> = CpiHandle::from(payer);
        let mut accounts_array: [CpiHandle<'_>; MAX_ATA_CREATE_EXTRA_ACCOUNTS + 7] =
            [payer_handle; MAX_ATA_CREATE_EXTRA_ACCOUNTS + 7];
        accounts_array[1] = CpiHandle::from(associated_token);
        accounts_array[2] = authority;
        accounts_array[3] = mint;
        accounts_array[4] = system_program;
        accounts_array[5] = token_program;
        accounts_array[6] = program;
        accounts_array[7..7 + extra_len].copy_from_slice(extra_accounts);

        crate::cpi::invoke_signed(&ix, &accounts_array[..7 + extra_len], signer_seeds)
    }

    #[cfg(feature = "pinocchio")]
    {
        let extra_len = extra_accounts.len();
        let mut addresses = [*payer.info.view.address(); MAX_ATA_CREATE_EXTRA_ACCOUNTS + 6];
        addresses[1] = *associated_token.info.view.address();
        addresses[2] = *authority.info.view.address();
        addresses[3] = *mint.info.view.address();
        addresses[4] = *system_program.info.view.address();
        addresses[5] = *token_program.info.view.address();
        for (slot, extra) in addresses[6..].iter_mut().zip(extra_accounts.iter()) {
            *slot = *extra.info.view.address();
        }

        let ix_accounts_all: [::pinocchio::instruction::InstructionAccount;
            MAX_ATA_CREATE_EXTRA_ACCOUNTS + 6] = core::array::from_fn(|i| match i {
            0 => ::pinocchio::instruction::InstructionAccount::writable_signer(&addresses[0]),
            1 => ::pinocchio::instruction::InstructionAccount::writable(&addresses[1]),
            2..=5 => ::pinocchio::instruction::InstructionAccount::readonly(&addresses[i]),
            _ => ::pinocchio::instruction::InstructionAccount::writable(&addresses[i]),
        });
        let ix_accounts = &ix_accounts_all[..extra_len + 6];

        let instruction = ::pinocchio::instruction::InstructionView {
            program_id: &::pinocchio_associated_token_account::ID,
            accounts: ix_accounts,
            data: &[CREATE_IDEMPOTENT],
        };

        let payer_handle: CpiHandle<'_> = CpiHandle::from(payer);
        let mut cpi_handles: [CpiHandle<'_>; MAX_ATA_CREATE_EXTRA_ACCOUNTS + 6] =
            core::array::from_fn(|_| payer_handle);
        cpi_handles[1] = CpiHandle::from(associated_token);
        cpi_handles[2] = authority;
        cpi_handles[3] = mint;
        cpi_handles[4] = system_program;
        cpi_handles[5] = token_program;
        cpi_handles[6..6 + extra_len].clone_from_slice(extra_accounts);

        crate::cpi::invoke_signed_pinocchio_handles(
            &instruction,
            &cpi_handles[..extra_len + 6],
            signer_seeds,
        )
    }
}

#[cfg(feature = "pinocchio")]
const CREATE: u8 = 0;
#[cfg(feature = "pinocchio")]
const CREATE_IDEMPOTENT: u8 = 1;

/// Sends `Create` or `CreateIdempotent`, whose accounts are `[payer, associated token, wallet,
/// mint, system program, token program]`.
#[cfg(feature = "pinocchio")]
fn invoke_create(
    program: &CpiHandle<'_>,
    handles: &[CpiHandle<'_>; 6],
    discriminator: u8,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    use ::pinocchio::instruction::InstructionAccount;

    let ix_accounts = [
        InstructionAccount::writable_signer(handles[0].info.view.address()),
        InstructionAccount::writable(handles[1].info.view.address()),
        InstructionAccount::readonly(handles[2].info.view.address()),
        InstructionAccount::readonly(handles[3].info.view.address()),
        InstructionAccount::readonly(handles[4].info.view.address()),
        InstructionAccount::readonly(handles[5].info.view.address()),
    ];
    crate::cpi::invoke_signed_pinocchio_paired_array(
        program,
        &ix_accounts,
        handles,
        &[discriminator],
        signer_seeds,
    )
}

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

#[cfg(test)]
#[path = "../tests/unit/associated_token.rs"]
mod tests;
