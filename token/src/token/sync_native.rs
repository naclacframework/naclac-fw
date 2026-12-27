//! `SyncNative`: recomputes a native (WSOL) token account's amount from its
//! lamport balance, with a variant that pads extra accounts onto the CPI.

#[cfg(feature = "pinocchio")]
use pinocchio::instruction::InstructionAccount;
#[cfg(not(feature = "pinocchio"))]
use {
    super::invoke::Role,
    crate::cpi::{invoke_signed_paired_slice, CpiAccount},
};
use {
    super::invoke::{invoke, SYNC_NATIVE},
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

    #[cfg(not(feature = "pinocchio"))]
    {
        let native_handle: CpiHandle<'_> = CpiHandle::from(native_token);
        let accounts: [CpiAccount<'_>; MAX_SYNC_NATIVE_EXTRA_ACCOUNTS + 2] =
            core::array::from_fn(|i| match (i, extra_accounts.get(i.wrapping_sub(2))) {
                (1, _) => CpiAccount {
                    handle: rent_sysvar,
                    is_signer: false,
                    is_writable: false,
                },
                (_, Some(extra)) => CpiAccount {
                    handle: *extra,
                    is_signer: false,
                    is_writable: true,
                },
                _ => CpiAccount {
                    handle: native_handle,
                    is_signer: false,
                    is_writable: true,
                },
            });
        let Some(used) = accounts.get(..extra_accounts.len() + 2) else {
            return Err(NaclacError::TooManyExtraAccounts.into());
        };

        invoke_signed_paired_slice(program, used, &[SYNC_NATIVE], &[])
    }

    #[cfg(feature = "pinocchio")]
    {
        let extra_len = extra_accounts.len();
        let mut addresses = [*native_token.info.view.address(); MAX_SYNC_NATIVE_EXTRA_ACCOUNTS + 2];
        addresses[1] = *rent_sysvar.info.view.address();
        for (slot, extra) in addresses[2..].iter_mut().zip(extra_accounts.iter()) {
            *slot = *extra.info.view.address();
        }

        let ix_accounts_all: [::pinocchio::instruction::InstructionAccount;
            MAX_SYNC_NATIVE_EXTRA_ACCOUNTS + 2] = core::array::from_fn(|i| match i {
            0 => ::pinocchio::instruction::InstructionAccount::writable(&addresses[0]),
            1 => ::pinocchio::instruction::InstructionAccount::readonly(&addresses[1]),
            _ => ::pinocchio::instruction::InstructionAccount::writable(&addresses[i]),
        });
        let ix_accounts = &ix_accounts_all[..extra_len + 2];

        let instruction = ::pinocchio::instruction::InstructionView {
            program_id: program.info.view.address(),
            accounts: ix_accounts,
            data: &[SYNC_NATIVE],
        };

        let native_handle: CpiHandle<'_> = native_token.into();
        let mut cpi_handles = [native_handle; MAX_SYNC_NATIVE_EXTRA_ACCOUNTS + 2];
        cpi_handles[1] = rent_sysvar;
        cpi_handles[2..2 + extra_len].clone_from_slice(extra_accounts);

        crate::cpi::invoke_signed_pinocchio_handles(
            &instruction,
            &cpi_handles[..extra_len + 2],
            &[],
        )
    }
}
