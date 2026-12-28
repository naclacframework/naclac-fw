//! CPI on the solana runtime: invoking through `CpiHandle`s and `CpiSigner`s, including the
//! allocation-free paired forms.

use super::{sdk, stable, CpiSigner};

pub fn invoke(
    instruction: &solana_instruction::Instruction,
    account_handles: &[crate::prelude::CpiHandle<'_>],
) -> crate::prelude::Result<()> {
    invoke_signed(instruction, account_handles, &[])
}

#[inline(never)]
pub fn invoke_signed(
    instruction: &solana_instruction::Instruction,
    account_handles: &[crate::prelude::CpiHandle<'_>],
    signers: &[CpiSigner<'_, '_>],
) -> crate::prelude::Result<()> {
    for account_meta in instruction.accounts.iter().filter(|meta| meta.is_writable) {
        let mut handles = account_handles.iter();
        if let Some(handle) = handles.find(|handle| *handle.info.key == account_meta.pubkey) {
            handle.check_writable()?;
        }
    }
    // SAFETY: every writable account of the call was checked above.
    unsafe { invoke_signed_unchecked(instruction, account_handles, signers) }
}

/// [`invoke_signed`] with `declared` followed by `listed`. The handles are on the stack when
/// they number at most `SLOTS`, and on the heap otherwise.
#[inline(never)]
pub fn invoke_signed_listed<'a, const SLOTS: usize>(
    instruction: &solana_instruction::Instruction,
    declared: &[crate::prelude::CpiHandle<'a>],
    listed: impl ExactSizeIterator<Item = crate::prelude::CpiHandle<'a>>,
    signers: &[CpiSigner<'_, '_>],
) -> crate::prelude::Result<()> {
    let count = declared.len().saturating_add(listed.len());
    let handles = declared.iter().copied().chain(listed);
    if count > SLOTS {
        let handles: crate::prelude::Vec<_> = handles.collect();
        return invoke_signed(instruction, &handles, signers);
    }

    let mut slots =
        [const { core::mem::MaybeUninit::<crate::prelude::CpiHandle<'a>>::uninit() }; SLOTS];
    let mut written = 0;
    slots.iter_mut().zip(handles).for_each(|(slot, handle)| {
        slot.write(handle);
        written += 1;
    });
    // SAFETY: the closure above wrote the first `written` slots.
    let handles = unsafe {
        core::slice::from_raw_parts(
            slots.as_ptr() as *const crate::prelude::CpiHandle<'a>,
            written,
        )
    };
    invoke_signed(instruction, handles, signers)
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
#[inline(never)]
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
        stable::{invoke_signed_raw, StableAccountMeta, StableInstruction},
    };

    let count = accounts.len();
    if count > MAX_PAIRED_ACCOUNTS {
        return Err(crate::prelude::ProgramError::InvalidArgument);
    }

    let mut metas = [StableAccountMeta {
        pubkey: program_id,
        is_signer: false,
        is_writable: false,
    }; MAX_PAIRED_ACCOUNTS];
    let mut infos = [const { MaybeUninit::<solana_account_info::AccountInfo<'_>>::uninit() };
        MAX_PAIRED_ACCOUNTS + 1];

    for ((meta, info), account) in metas.iter_mut().zip(infos.iter_mut()).zip(accounts) {
        if account.is_writable {
            account.handle.check_writable()?;
        }
        *meta = StableAccountMeta {
            pubkey: *account.handle.info.key,
            is_signer: account.is_signer,
            is_writable: account.is_writable,
        };
        copy_account_into(info, &account.handle);
    }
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
    invoke_signed_raw(
        &StableInstruction::new(program_id, metas, data),
        infos,
        CpiSigner::as_seed_slices(signers),
    )
}

#[cfg(test)]
#[path = "../../tests/unit/cpi/solana.rs"]
mod tests;
