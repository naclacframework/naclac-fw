//! `Create` and `CreateIdempotent`, encoded by hand with one body for both runtimes: the official
//! builder derives the address on-chain.

use crate::{
    prelude::{CpiHandle, CpiHandleMut, CpiSigner, NaclacError, Result},
    token::invoke::{send_as, send_counted, Role},
};

/// The most accounts `create_idempotent_with_extra_accounts_signed` appends.
pub const MAX_ATA_CREATE_EXTRA_ACCOUNTS: usize = 4;

pub(super) const CREATE: [u8; 1] = [0];
pub(super) const CREATE_IDEMPOTENT: [u8; 1] = [1];

/// The roles of `[payer, associated token, wallet, mint, system program, token program]`.
pub(super) const CREATE_ROLES: [Role; 6] = [
    Role::WritableSigner,
    Role::Writable,
    Role::Readonly,
    Role::Readonly,
    Role::Readonly,
    Role::Readonly,
];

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

impl<'a> AtaCpiAccounts<'a> {
    /// The handles in the instruction's account order.
    #[inline(always)]
    fn into_handles(self) -> [CpiHandle<'a>; 6] {
        [
            self.payer.into(),
            self.associated_token.into(),
            self.authority,
            self.mint,
            self.system_program,
            self.token_program,
        ]
    }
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
    send_as(
        program,
        accounts.into_handles(),
        CREATE_ROLES,
        &CREATE,
        signer_seeds,
    )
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
    send_as(
        program,
        accounts.into_handles(),
        CREATE_ROLES,
        &CREATE_IDEMPOTENT,
        signer_seeds,
    )
}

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
    let handles = accounts.into_handles();
    let mut all = [(handles[0], Role::Writable); MAX_ATA_CREATE_EXTRA_ACCOUNTS + 6];
    for (slot, account) in all.iter_mut().zip(handles.into_iter().zip(CREATE_ROLES)) {
        *slot = account;
    }
    for (slot, extra) in all[6..].iter_mut().zip(extra_accounts) {
        *slot = (*extra, Role::Writable);
    }
    send_counted(
        program,
        &all,
        extra_accounts.len() + 6,
        &CREATE_IDEMPOTENT,
        signer_seeds,
    )
}
