//! CPI on the solana runtime: invoking through `CpiHandle`s and `CpiSigner`s, including the
//! allocation-free paired forms.

use super::{sdk, stable, CpiSigner};

pub fn invoke(
    instruction: &solana_instruction::Instruction,
    account_handles: &[crate::prelude::CpiHandle<'_>],
) -> crate::prelude::Result<()> {
    invoke_signed(instruction, account_handles, &[])
}

pub fn invoke_signed(
    instruction: &solana_instruction::Instruction,
    account_handles: &[crate::prelude::CpiHandle<'_>],
    signers: &[CpiSigner<'_, '_>],
) -> crate::prelude::Result<()> {
    let mut infos = crate::prelude::Vec::with_capacity(account_handles.len());
    for handle in account_handles {
        // SAFETY: the infos live only for this call, and the handles keep the accounts alive.
        unsafe {
            infos.push(handle.info.to_lifetime());
        }
    }
    stable::check_writable_borrows(
        instruction
            .accounts
            .iter()
            .map(|account_meta| (&account_meta.pubkey, account_meta.is_writable)),
        &infos,
    )?;
    sdk::invoke_signed_unchecked(instruction, &infos, CpiSigner::as_seed_slices(signers))
}

/// [`invoke`] without the borrow checks.
///
/// # Safety
///
/// No writable account of the call may have its data or lamports borrowed (a live `Ref` or
/// `RefMut`) while it runs: nothing here checks it.
pub unsafe fn invoke_unchecked(
    instruction: &solana_instruction::Instruction,
    account_handles: &[crate::prelude::CpiHandle<'_>],
) -> crate::prelude::Result<()> {
    // SAFETY: the caller upholds this function's contract, which is the callee's.
    unsafe { invoke_signed_unchecked(instruction, account_handles, &[]) }
}

/// [`invoke_signed`] without the borrow checks.
///
/// # Safety
///
/// No writable account of the call may have its data or lamports borrowed (a live `Ref` or
/// `RefMut`) while it runs: nothing here checks it.
pub unsafe fn invoke_signed_unchecked(
    instruction: &solana_instruction::Instruction,
    account_handles: &[crate::prelude::CpiHandle<'_>],
    signers: &[CpiSigner<'_, '_>],
) -> crate::prelude::Result<()> {
    let mut infos = crate::prelude::Vec::with_capacity(account_handles.len());
    for handle in account_handles {
        // SAFETY: the infos live only for this call, and the handles keep the accounts alive.
        unsafe {
            infos.push(handle.info.to_lifetime());
        }
    }
    sdk::invoke_signed_unchecked(instruction, &infos, CpiSigner::as_seed_slices(signers))
}

/// One account of a fixed-size CPI: its handle and the role it plays in the
/// instruction.
#[derive(Clone, Copy)]
pub struct CpiAccount<'a> {
    pub handle: crate::prelude::CpiHandle<'a>,
    pub is_signer: bool,
    pub is_writable: bool,
}

/// The most accounts [`invoke_signed_paired`] takes, the program excluded.
pub const MAX_PAIRED_ACCOUNTS: usize = 8;

/// Allocation-free borrow-checked CPI; compile-time capped at [`MAX_PAIRED_ACCOUNTS`].
#[inline(always)]
pub fn invoke_signed_paired<const N: usize>(
    program: crate::prelude::CpiHandle<'_>,
    accounts: &[CpiAccount<'_>; N],
    data: &[u8],
    signers: &[CpiSigner<'_, '_>],
) -> crate::prelude::Result<()> {
    const { assert!(N <= MAX_PAIRED_ACCOUNTS) };
    invoke_signed_paired_slice(program, accounts, data, signers)
}

/// Copies `handle` bitwise as SDK `AccountInfo`; `slot` must never be dropped
/// because it aliases `Rc` counts without incrementing them.
#[inline(always)]
fn copy_account_into(
    slot: &mut core::mem::MaybeUninit<solana_account_info::AccountInfo<'_>>,
    handle: &crate::prelude::CpiHandle<'_>,
) {
    let data: *const crate::prelude::UncheckedAccountData = handle.info.data_ref();
    // SAFETY: `UncheckedAccountData` has the SDK `AccountInfo`'s exact layout (the
    // same cast `to_lifetime` relies on), and `handle` keeps the account alive.
    slot.write(unsafe { core::ptr::read(data as *const solana_account_info::AccountInfo<'_>) });
}

/// [`invoke_signed_paired`] for runtime lengths; errors if `accounts.len() > MAX_PAIRED_ACCOUNTS`.
#[inline(always)]
pub fn invoke_signed_paired_slice(
    program: crate::prelude::CpiHandle<'_>,
    accounts: &[CpiAccount<'_>],
    data: &[u8],
    signers: &[CpiSigner<'_, '_>],
) -> crate::prelude::Result<()> {
    invoke_signed_slice(*program.info.key, Some(&program), accounts, data, signers)
}

/// [`invoke_signed_paired_slice`] for built-in programs omitted from `accounts`.
#[inline(always)]
pub(crate) fn invoke_signed_builtin_slice(
    program_id: solana_address::Address,
    accounts: &[CpiAccount<'_>],
    data: &[u8],
    signers: &[CpiSigner<'_, '_>],
) -> crate::prelude::Result<()> {
    invoke_signed_slice(program_id, None, accounts, data, signers)
}

#[inline(never)]
fn invoke_signed_slice(
    program_id: solana_address::Address,
    program: Option<&crate::prelude::CpiHandle<'_>>,
    accounts: &[CpiAccount<'_>],
    data: &[u8],
    signers: &[CpiSigner<'_, '_>],
) -> crate::prelude::Result<()> {
    use {
        core::mem::MaybeUninit,
        stable::{check_writable_borrows, invoke_signed_raw, StableAccountMeta, StableInstruction},
    };

    let mut metas = [StableAccountMeta {
        pubkey: program_id,
        is_signer: false,
        is_writable: false,
    }; MAX_PAIRED_ACCOUNTS];
    let mut infos = [const { MaybeUninit::<solana_account_info::AccountInfo<'_>>::uninit() };
        MAX_PAIRED_ACCOUNTS + 1];

    for ((meta, info), account) in metas.iter_mut().zip(infos.iter_mut()).zip(accounts) {
        *meta = StableAccountMeta {
            pubkey: *account.handle.info.key,
            is_signer: account.is_signer,
            is_writable: account.is_writable,
        };
        copy_account_into(info, &account.handle);
    }
    let count = accounts.len();
    let (Some(metas), Some(program_slot)) = (metas.get(..count), infos.get_mut(count)) else {
        return Err(crate::prelude::ProgramError::InvalidArgument);
    };
    let info_count = match program {
        Some(program) => {
            copy_account_into(program_slot, program);
            count.wrapping_add(1)
        }
        None => count,
    };

    // SAFETY: the first `info_count` slots of `infos` were written above.
    let infos = unsafe {
        core::slice::from_raw_parts(
            infos.as_ptr() as *const solana_account_info::AccountInfo<'_>,
            info_count,
        )
    };
    check_writable_borrows(
        metas
            .iter()
            .map(|account_meta| (&account_meta.pubkey, account_meta.is_writable)),
        infos,
    )?;
    invoke_signed_raw(
        &StableInstruction::new(program_id, metas, data),
        infos,
        CpiSigner::as_seed_slices(signers),
    )
}

#[cfg(test)]
#[path = "../../tests/unit/cpi/solana.rs"]
mod tests;
