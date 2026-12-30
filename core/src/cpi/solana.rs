//! CPI on the solana runtime: invoking through `CpiHandle`s and `CpiSigner`s, including the
//! allocation-free paired forms.

use {
    super::{
        limits::MAX_CPI_ACCOUNTS,
        stable::{invoke_signed_raw, StableAccountMeta, StableInstruction},
        CpiSigner,
    },
    core::mem::MaybeUninit,
};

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

/// [`invoke_signed`] taking the parts of an instruction, so the caller builds no
/// `Instruction` and nothing goes on the heap for up to [`MAX_CPI_ACCOUNTS`] handles.
#[inline(never)]
pub fn invoke_signed_parts(
    program_id: &solana_address::Address,
    metas: &[solana_instruction::AccountMeta],
    data: &[u8],
    account_handles: &[crate::prelude::CpiHandle<'_>],
    signers: &[CpiSigner<'_, '_>],
) -> crate::prelude::Result<()> {
    for account_meta in metas.iter().filter(|meta| meta.is_writable) {
        let mut handles = account_handles.iter();
        if let Some(handle) = handles.find(|handle| *handle.info.key == account_meta.pubkey) {
            handle.check_writable()?;
        }
    }
    invoke_with_handles::<MAX_CPI_ACCOUNTS>(
        &StableInstruction::from_parts(*program_id, metas, data),
        account_handles,
        signers,
    )
}

/// Borrow-checked CPI to `program_id` with the `declared` accounts then the `listed` ones, each
/// given with whether it is sent writable and as a signer. Up to `SLOTS` accounts, everything
/// built for the call is on the stack; a call with more builds it on the heap.
#[inline(never)]
pub fn invoke_signed_accounts<'a, const SLOTS: usize>(
    program_id: &solana_address::Address,
    declared: &[(crate::prelude::CpiHandle<'a>, bool, bool)],
    listed: impl ExactSizeIterator<Item = (crate::prelude::CpiHandle<'a>, bool, bool)> + Clone,
    data: &[u8],
    signers: &[CpiSigner<'_, '_>],
) -> crate::prelude::Result<()> {
    let count = declared.len().saturating_add(listed.len());
    let accounts = declared.iter().copied().chain(listed);
    for (handle, is_writable, _) in accounts.clone() {
        if is_writable {
            handle.check_writable()?;
        }
    }

    let mut meta_slots = [const { MaybeUninit::<StableAccountMeta>::uninit() }; SLOTS];
    let mut meta_heap = crate::prelude::Vec::new();
    let metas = stack_or_heap(
        &mut meta_slots,
        &mut meta_heap,
        count,
        accounts
            .clone()
            .map(|(handle, is_writable, is_signer)| StableAccountMeta {
                pubkey: *handle.info.key,
                is_signer,
                is_writable,
            }),
    );
    let mut handle_slots =
        [const { MaybeUninit::<crate::prelude::CpiHandle<'a>>::uninit() }; SLOTS];
    let mut handle_heap = crate::prelude::Vec::new();
    let handles = stack_or_heap(
        &mut handle_slots,
        &mut handle_heap,
        count,
        accounts.map(|(handle, _, _)| handle),
    );

    invoke_with_handles::<SLOTS>(
        &StableInstruction::new(*program_id, metas, data),
        handles,
        signers,
    )
}

/// Puts `count` items into `stack`, or into `heap` when they do not fit.
#[inline(always)]
fn stack_or_heap<'s, T: Copy>(
    stack: &'s mut [MaybeUninit<T>],
    heap: &'s mut crate::prelude::Vec<T>,
    count: usize,
    items: impl Iterator<Item = T>,
) -> &'s [T] {
    if count > stack.len() {
        heap.reserve_exact(count);
        heap.extend(items);
        return heap;
    }
    let mut written = 0;
    stack.iter_mut().zip(items).for_each(|(slot, item)| {
        slot.write(item);
        written += 1;
    });
    // SAFETY: the closure above wrote the first `written` slots.
    unsafe { core::slice::from_raw_parts(stack.as_ptr().cast::<T>(), written) }
}

/// Invokes `instruction` with the account of each handle, without borrow checks. The account
/// infos are on the stack up to `SLOTS` of them and on the heap above it.
#[inline(never)]
fn invoke_with_handles<const SLOTS: usize>(
    instruction: &StableInstruction<'_>,
    account_handles: &[crate::prelude::CpiHandle<'_>],
    signers: &[CpiSigner<'_, '_>],
) -> crate::prelude::Result<()> {
    let mut slots =
        [const { MaybeUninit::<solana_account_info::AccountInfo<'_>>::uninit() }; SLOTS];
    let mut heap = crate::prelude::Vec::new();
    let infos = if account_handles.len() > SLOTS {
        heap.reserve_exact(account_handles.len());
        for handle in account_handles {
            // SAFETY: the infos live only for this call, and the handles keep the accounts alive.
            heap.push(unsafe { handle.info.to_lifetime() });
        }
        &heap[..]
    } else {
        for (slot, handle) in slots.iter_mut().zip(account_handles) {
            copy_account_into(slot, handle);
        }
        // SAFETY: the first `account_handles.len()` slots were written above.
        unsafe {
            core::slice::from_raw_parts(
                slots.as_ptr() as *const solana_account_info::AccountInfo<'_>,
                account_handles.len(),
            )
        }
    };
    invoke_signed_raw(instruction, infos, CpiSigner::as_seed_slices(signers))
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
    invoke_with_handles::<MAX_CPI_ACCOUNTS>(
        &StableInstruction::from_instruction(instruction),
        account_handles,
        signers,
    )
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
pub(super) fn copy_account_into(
    slot: &mut MaybeUninit<solana_account_info::AccountInfo<'_>>,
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
    let count = accounts.len();
    if count > MAX_PAIRED_ACCOUNTS {
        return Err(crate::prelude::ProgramError::InvalidArgument);
    }

    let mut metas = [const { MaybeUninit::<StableAccountMeta>::uninit() }; MAX_PAIRED_ACCOUNTS];
    let mut infos = [const { MaybeUninit::<solana_account_info::AccountInfo<'_>>::uninit() };
        MAX_PAIRED_ACCOUNTS + 1];

    for ((meta, info), account) in metas.iter_mut().zip(infos.iter_mut()).zip(accounts) {
        if account.is_writable {
            account.handle.check_writable()?;
        }
        meta.write(StableAccountMeta {
            pubkey: *account.handle.info.key,
            is_signer: account.is_signer,
            is_writable: account.is_writable,
        });
        copy_account_into(info, &account.handle);
    }
    let Some(program_slot) = infos.get_mut(count) else {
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
    // SAFETY: `count` is at most the length of `metas`, and the loop wrote that many.
    let metas =
        unsafe { core::slice::from_raw_parts(metas.as_ptr().cast::<StableAccountMeta>(), count) };
    invoke_signed_raw(
        &StableInstruction::new(program_id, metas, data),
        infos,
        CpiSigner::as_seed_slices(signers),
    )
}

#[cfg(test)]
#[path = "../../tests/unit/cpi/solana.rs"]
mod tests;
