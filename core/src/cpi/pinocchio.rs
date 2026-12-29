//! CPI on the pinocchio runtime: invoking through `CpiHandle`s and `CpiSigner`s, checked and
//! unchecked.

use super::CpiSigner;

impl<'a> AsRef<::pinocchio::AccountView> for crate::prelude::CpiHandle<'a> {
    #[inline(always)]
    fn as_ref(&self) -> &::pinocchio::AccountView {
        &self.info.view
    }
}

pub fn invoke_pinocchio(
    instruction: &::pinocchio::instruction::InstructionView,
    account_handles: &[crate::prelude::CpiHandle<'_>],
) -> crate::prelude::Result<()> {
    invoke_signed_pinocchio_handles(instruction, account_handles, &[])
}

#[inline(never)]
pub fn invoke_signed_pinocchio_handles(
    instruction: &::pinocchio::instruction::InstructionView,
    account_handles: &[crate::prelude::CpiHandle<'_>],
    signers: &[CpiSigner<'_, '_>],
) -> crate::prelude::Result<()> {
    invoke_signed_indexed::<true, { crate::prelude::MAX_CPI_ACCOUNTS }>(
        instruction,
        account_handles,
        signers,
    )
}

/// [`invoke_signed_pinocchio_handles`] reserving stack room for `SLOTS` accounts instead of
/// `MAX_CPI_ACCOUNTS`; a call with more fails.
#[inline(never)]
pub fn invoke_signed_pinocchio_handles_with_bounds<const SLOTS: usize>(
    instruction: &::pinocchio::instruction::InstructionView,
    account_handles: &[crate::prelude::CpiHandle<'_>],
    signers: &[CpiSigner<'_, '_>],
) -> crate::prelude::Result<()> {
    invoke_signed_indexed::<true, SLOTS>(instruction, account_handles, signers)
}

/// Borrow-checked CPI skipping address matching; caller must ensure
/// `instruction.accounts[i]` matches `account_handles[i]`.
#[inline(never)]
pub fn invoke_signed_pinocchio_paired(
    instruction: &::pinocchio::instruction::InstructionView,
    account_handles: &[crate::prelude::CpiHandle<'_>],
    signers: &[CpiSigner<'_, '_>],
) -> crate::prelude::Result<()> {
    invoke_signed_indexed::<false, { crate::prelude::MAX_CPI_ACCOUNTS }>(
        instruction,
        account_handles,
        signers,
    )
}

/// [`invoke_signed_pinocchio_paired`] reserving stack room for `SLOTS` accounts instead of
/// `MAX_CPI_ACCOUNTS`; a call with more fails.
#[inline(never)]
pub fn invoke_signed_pinocchio_paired_with_bounds<const SLOTS: usize>(
    instruction: &::pinocchio::instruction::InstructionView,
    account_handles: &[crate::prelude::CpiHandle<'_>],
    signers: &[CpiSigner<'_, '_>],
) -> crate::prelude::Result<()> {
    invoke_signed_indexed::<false, SLOTS>(instruction, account_handles, signers)
}

/// Borrow-checked CPI to `program` for a list whose length is known only at run time:
/// `accounts` gives each handle with whether it is sent writable and as a signer. Up to
/// `SLOTS` accounts are on the stack, and only the entries sent are written. A call with more
/// is built on the heap with the `cpi-heap` feature, and fails without it.
#[inline(never)]
pub fn invoke_signed_pinocchio_listed<'a, const SLOTS: usize>(
    program: &crate::prelude::CpiHandle<'_>,
    accounts: impl Iterator<Item = (crate::prelude::CpiHandle<'a>, bool, bool)> + Clone,
    data: &[u8],
    signers: &[CpiSigner<'_, '_>],
) -> crate::prelude::Result<()> {
    if accounts.clone().count() > SLOTS {
        return invoke_listed_above_stack(program, accounts, data, signers);
    }

    let mut handles =
        [const { core::mem::MaybeUninit::<crate::prelude::CpiHandle<'a>>::uninit() }; SLOTS];
    let mut count = 0;
    handles
        .iter_mut()
        .zip(accounts.clone())
        .for_each(|(slot, (handle, _, _))| {
            slot.write(handle);
            count += 1;
        });
    // SAFETY: the closure above wrote the first `count` slots.
    let handles = unsafe {
        core::slice::from_raw_parts(
            handles.as_ptr() as *const crate::prelude::CpiHandle<'a>,
            count,
        )
    };

    let mut metas = [const {
        core::mem::MaybeUninit::<::pinocchio::instruction::InstructionAccount>::uninit()
    }; SLOTS];
    let mut written = 0;
    metas
        .iter_mut()
        .zip(handles)
        .zip(accounts)
        .for_each(|((slot, handle), (_, is_writable, is_signer))| {
            slot.write(::pinocchio::instruction::InstructionAccount::new(
                handle.info.view.address(),
                is_writable,
                is_signer,
            ));
            written += 1;
        });
    // SAFETY: the closure above wrote the first `written` slots.
    let metas = unsafe {
        core::slice::from_raw_parts(
            metas.as_ptr() as *const ::pinocchio::instruction::InstructionAccount,
            written,
        )
    };

    let instruction = ::pinocchio::instruction::InstructionView {
        program_id: program.info.view.address(),
        accounts: metas,
        data,
    };
    invoke_signed_pinocchio_paired_with_bounds::<SLOTS>(&instruction, handles, signers)
}

#[cfg(not(feature = "cpi-heap"))]
fn invoke_listed_above_stack<'a>(
    _program: &crate::prelude::CpiHandle<'_>,
    _accounts: impl Iterator<Item = (crate::prelude::CpiHandle<'a>, bool, bool)>,
    _data: &[u8],
    _signers: &[CpiSigner<'_, '_>],
) -> crate::prelude::Result<()> {
    Err(crate::prelude::NaclacError::TooManyCpiAccounts.into())
}

#[cfg(feature = "cpi-heap")]
#[inline(never)]
fn invoke_listed_above_stack<'a>(
    program: &crate::prelude::CpiHandle<'_>,
    accounts: impl Iterator<Item = (crate::prelude::CpiHandle<'a>, bool, bool)> + Clone,
    data: &[u8],
    signers: &[CpiSigner<'_, '_>],
) -> crate::prelude::Result<()> {
    let count = accounts.clone().count();
    let mut handles = crate::prelude::Vec::with_capacity(count);
    for (handle, is_writable, _) in accounts.clone() {
        if is_writable {
            handle.check_writable()?;
        }
        handles.push(handle);
    }
    let mut metas = crate::prelude::Vec::with_capacity(count);
    for (handle, (_, is_writable, is_signer)) in handles.iter().zip(accounts) {
        metas.push(::pinocchio::instruction::InstructionAccount::new(
            handle.info.view.address(),
            is_writable,
            is_signer,
        ));
    }
    let mut cpi_accounts =
        crate::prelude::Vec::<::pinocchio::cpi::CpiAccount>::with_capacity(handles.len());
    for (slot, handle) in cpi_accounts.spare_capacity_mut().iter_mut().zip(&handles) {
        ::pinocchio::cpi::CpiAccount::init_from_account_view(&handle.info.view, slot);
    }
    // SAFETY: the capacity is at least `handles.len()`, and the loop wrote that many.
    unsafe { cpi_accounts.set_len(handles.len()) };

    let instruction = ::pinocchio::instruction::InstructionView {
        program_id: program.info.view.address(),
        accounts: &metas,
        data,
    };
    // SAFETY: every writable account was checked to be unborrowed above.
    unsafe {
        ::pinocchio::cpi::invoke_signed_unchecked(
            &instruction,
            &cpi_accounts,
            CpiSigner::as_pinocchio(signers),
        );
    }
    Ok(())
}

/// Borrow-checked CPI passing `account_handles[i]` as `instruction.accounts[i]`. With
/// `MATCH_ADDRESSES` it fails with `InvalidArgument` where their addresses differ. Its array
/// of `SLOTS` accounts is in the frame of the never-inlined function it is inlined into.
#[inline(always)]
fn invoke_signed_indexed<const MATCH_ADDRESSES: bool, const SLOTS: usize>(
    instruction: &::pinocchio::instruction::InstructionView,
    account_handles: &[crate::prelude::CpiHandle<'_>],
    signers: &[CpiSigner<'_, '_>],
) -> crate::prelude::Result<()> {
    const { assert!(SLOTS <= crate::prelude::MAX_CPI_ACCOUNTS) };
    let accounts_len = instruction.accounts.len();
    if accounts_len > SLOTS {
        return Err(crate::prelude::NaclacError::TooManyCpiAccounts.into());
    }
    if account_handles.len() < accounts_len {
        return Err(crate::prelude::NaclacError::NotEnoughAccountKeys.into());
    }

    let mut cpi_accounts_arr =
        [const { core::mem::MaybeUninit::<::pinocchio::cpi::CpiAccount>::uninit() }; SLOTS];
    let handles = &account_handles[..accounts_len];
    let slots = &mut cpi_accounts_arr[..accounts_len];
    for ((meta, handle), slot) in instruction
        .accounts
        .iter()
        .zip(handles.iter())
        .zip(slots.iter_mut())
    {
        if MATCH_ADDRESSES {
            if handle.info.view.address() != meta.address {
                return Err(crate::prelude::ProgramError::InvalidArgument);
            }
        } else {
            debug_assert!(handle.info.view.address() == meta.address);
        }
        if meta.is_writable {
            handle.check_writable()?;
        }
        ::pinocchio::cpi::CpiAccount::init_from_account_view(&handle.info.view, slot);
    }
    // SAFETY: loop initialized the first `accounts_len` slots.
    let cpi_accounts = unsafe {
        core::slice::from_raw_parts(
            cpi_accounts_arr.as_ptr() as *const ::pinocchio::cpi::CpiAccount,
            accounts_len,
        )
    };

    // SAFETY: every writable account was checked to be unborrowed above.
    unsafe {
        ::pinocchio::cpi::invoke_signed_unchecked(
            instruction,
            cpi_accounts,
            CpiSigner::as_pinocchio(signers),
        );
    }
    Ok(())
}

/// Fixed-size [`invoke_signed_pinocchio_paired`]; `accounts[i]` must match `handles[i]`.
/// Takes at most 32 accounts, as it is inlined; use the slice form for more.
#[inline(always)]
pub fn invoke_signed_pinocchio_paired_array<const N: usize>(
    program: &crate::prelude::CpiHandle<'_>,
    accounts: &[::pinocchio::instruction::InstructionAccount<'_>; N],
    handles: &[crate::prelude::CpiHandle<'_>; N],
    data: &[u8],
    signers: &[CpiSigner<'_, '_>],
) -> crate::prelude::Result<()> {
    invoke_signed_pinocchio_paired_array_builtin(
        program.info.view.address(),
        accounts,
        handles,
        data,
        signers,
    )
}

/// Fixed-size paired CPI for built-in programs omitted from `handles`.
/// `accounts[i]` must match `handles[i]`.
#[inline(always)]
pub fn invoke_signed_pinocchio_paired_array_builtin<const N: usize>(
    program_id: &::pinocchio::Address,
    accounts: &[::pinocchio::instruction::InstructionAccount<'_>; N],
    handles: &[crate::prelude::CpiHandle<'_>; N],
    data: &[u8],
    signers: &[CpiSigner<'_, '_>],
) -> crate::prelude::Result<()> {
    const { assert!(N <= super::limits::MAX_INLINE_CPI_ACCOUNTS) };

    let instruction = ::pinocchio::instruction::InstructionView {
        program_id,
        accounts,
        data,
    };

    let mut cpi_accounts_arr =
        [const { core::mem::MaybeUninit::<::pinocchio::cpi::CpiAccount>::uninit() }; N];
    let mut i = 0;
    while i < N {
        debug_assert!(handles[i].info.view.address() == accounts[i].address);
        if accounts[i].is_writable {
            handles[i].check_writable()?;
        }
        ::pinocchio::cpi::CpiAccount::init_from_account_view(
            &handles[i].info.view,
            &mut cpi_accounts_arr[i],
        );
        i += 1;
    }
    // SAFETY: the loop above initialised all `N` slots.
    let cpi_accounts = unsafe {
        core::slice::from_raw_parts(
            cpi_accounts_arr.as_ptr() as *const ::pinocchio::cpi::CpiAccount,
            N,
        )
    };

    // SAFETY: every writable account was checked to be unborrowed above.
    unsafe {
        ::pinocchio::cpi::invoke_signed_unchecked(
            &instruction,
            cpi_accounts,
            CpiSigner::as_pinocchio(signers),
        );
    }
    Ok(())
}

/// [`invoke_pinocchio`] without the borrow checks.
///
/// # Safety
///
/// No writable account of the call may have its data borrowed while it runs: nothing here
/// checks it.
pub unsafe fn invoke_pinocchio_unchecked(
    instruction: &::pinocchio::instruction::InstructionView,
    account_handles: &[crate::prelude::CpiHandle<'_>],
) -> crate::prelude::Result<()> {
    // SAFETY: the caller upholds this function's contract, which is the callee's.
    unsafe { invoke_signed_pinocchio_handles_unchecked(instruction, account_handles, &[]) }
}

/// [`invoke_signed_pinocchio_handles`] without the borrow checks.
///
/// # Safety
///
/// No writable account of the call may have its data borrowed while it runs: nothing here
/// checks it.
#[inline(never)]
pub unsafe fn invoke_signed_pinocchio_handles_unchecked(
    instruction: &::pinocchio::instruction::InstructionView,
    account_handles: &[crate::prelude::CpiHandle<'_>],
    signers: &[CpiSigner<'_, '_>],
) -> crate::prelude::Result<()> {
    if account_handles.len() > crate::prelude::MAX_CPI_ACCOUNTS {
        return Err(crate::prelude::NaclacError::TooManyCpiAccounts.into());
    }

    let mut cpi_accounts_arr =
        [const { core::mem::MaybeUninit::<::pinocchio::cpi::CpiAccount>::uninit() };
            crate::prelude::MAX_CPI_ACCOUNTS];
    let cpi_accounts_len = account_handles.len();
    for (uninit, handle) in cpi_accounts_arr
        .iter_mut()
        .take(cpi_accounts_len)
        .zip(account_handles.iter())
    {
        uninit.write(::pinocchio::cpi::CpiAccount::from(&handle.info.view));
    }
    // SAFETY: the loop above initialised the first `cpi_accounts_len` slots.
    let cpi_accounts = unsafe {
        core::slice::from_raw_parts(
            cpi_accounts_arr.as_ptr() as *const ::pinocchio::cpi::CpiAccount,
            cpi_accounts_len,
        )
    };

    // SAFETY: this variant skips the borrow checks by contract; the caller answers for them.
    unsafe {
        ::pinocchio::cpi::invoke_signed_unchecked(
            instruction,
            cpi_accounts,
            CpiSigner::as_pinocchio(signers),
        );
    }
    Ok(())
}

/// Checked CPI from raw `AccountView`s instead of `CpiHandle`s.
#[inline(never)]
pub fn invoke_signed_pinocchio(
    instruction: &::pinocchio::instruction::InstructionView,
    unchecked_accounts: &[::pinocchio::AccountView],
    signers: &[CpiSigner<'_, '_>],
) -> crate::prelude::Result<()> {
    ::pinocchio::cpi::invoke_signed_with_bounds::<{ crate::prelude::MAX_CPI_ACCOUNTS }, _>(
        instruction,
        unchecked_accounts,
        CpiSigner::as_pinocchio(signers),
    )
}

/// [`invoke_signed_pinocchio`] without the borrow checks.
///
/// # Safety
///
/// No writable account of the call may have its data borrowed while it runs: nothing here
/// checks it.
#[inline(never)]
pub unsafe fn invoke_signed_pinocchio_unchecked(
    instruction: &::pinocchio::instruction::InstructionView,
    unchecked_accounts: &[::pinocchio::AccountView],
    signers: &[CpiSigner<'_, '_>],
) -> crate::prelude::Result<()> {
    if unchecked_accounts.len() > crate::prelude::MAX_CPI_ACCOUNTS {
        return Err(crate::prelude::NaclacError::TooManyCpiAccounts.into());
    }

    let mut cpi_accounts_arr =
        [const { core::mem::MaybeUninit::<::pinocchio::cpi::CpiAccount>::uninit() };
            crate::prelude::MAX_CPI_ACCOUNTS];
    let cpi_accounts_len = unchecked_accounts.len();
    for (uninit, view) in cpi_accounts_arr
        .iter_mut()
        .take(cpi_accounts_len)
        .zip(unchecked_accounts.iter())
    {
        uninit.write(::pinocchio::cpi::CpiAccount::from(view));
    }
    // SAFETY: the loop above initialised the first `cpi_accounts_len` slots.
    let cpi_accounts = unsafe {
        core::slice::from_raw_parts(
            cpi_accounts_arr.as_ptr() as *const ::pinocchio::cpi::CpiAccount,
            cpi_accounts_len,
        )
    };

    // SAFETY: this variant skips the borrow checks by contract; the caller answers for them.
    unsafe {
        ::pinocchio::cpi::invoke_signed_unchecked(
            instruction,
            cpi_accounts,
            CpiSigner::as_pinocchio(signers),
        );
    }
    Ok(())
}
