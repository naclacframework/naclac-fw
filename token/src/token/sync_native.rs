//! `SyncNative`: recomputes a native (WSOL) token account's amount from its
//! lamport balance, with a variant that pads extra accounts onto the CPI.

#[cfg(feature = "pinocchio")]
use pinocchio::instruction::InstructionAccount;
use {
    super::invoke::{invoke, send_with_writable_tail, Role, SYNC_NATIVE},
    crate::prelude::{CpiHandle, CpiHandleMut, NaclacError, Result},
};

/// Permissionless (no authority signer, so no `_signed` variant).
pub(crate) fn sync_native(program: CpiHandle<'_>, native_token: CpiHandleMut<'_>) -> Result<()> {
    #[cfg(not(feature = "pinocchio"))]
    {
        invoke(
            program,
            [(CpiHandle::from(native_token), Role::Writable)],
            &[SYNC_NATIVE],
            &[],
        )
    }

    #[cfg(feature = "pinocchio")]
    {
        let native_token = CpiHandle::from(native_token);
        let accounts = [InstructionAccount::writable(
            native_token.info.view.address(),
        )];
        invoke(&program, &accounts, &[native_token], &[SYNC_NATIVE], &[])
    }
}

/// Max pass-through accounts after `native_token` and `rent_sysvar`.
pub const MAX_SYNC_NATIVE_EXTRA_ACCOUNTS: usize = 4;

/// Like `sync_native`, with `rent_sysvar` in slot 1 and `extra_accounts` starting at slot 2.
///
/// Classic Token reserves slot 1 specifically for the Rent sysvar and rejects an arbitrary
/// account there with `InvalidArgument`. Passing every other account touched by a preceding
/// raw `sub_lamports`/`add_lamports` mutation lets the runtime reconcile the balanced lamport
/// deltas together on CPI entry.
pub(crate) fn sync_native_with_extra_accounts(
    program: CpiHandle<'_>,
    native_token: CpiHandleMut<'_>,
    rent_sysvar: CpiHandle<'_>,
    extra_accounts: &[CpiHandle<'_>],
) -> Result<()> {
    if extra_accounts.len() > MAX_SYNC_NATIVE_EXTRA_ACCOUNTS {
        return Err(NaclacError::TooManyExtraAccounts.into());
    }
    send_with_writable_tail::<2, { MAX_SYNC_NATIVE_EXTRA_ACCOUNTS + 2 }>(
        program,
        [native_token.into(), rent_sysvar],
        [Role::Writable, Role::Readonly],
        extra_accounts,
        &[SYNC_NATIVE],
        &[],
    )
}
