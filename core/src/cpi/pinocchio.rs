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
    invoke_signed_indexed::<true>(instruction, account_handles, signers)
}

/// Borrow-checked CPI skipping address matching; caller must ensure
/// `instruction.accounts[i]` matches `account_handles[i]`.
#[inline(never)]
pub fn invoke_signed_pinocchio_paired(
    instruction: &::pinocchio::instruction::InstructionView,
    account_handles: &[crate::prelude::CpiHandle<'_>],
    signers: &[CpiSigner<'_, '_>],
) -> crate::prelude::Result<()> {
    invoke_signed_indexed::<false>(instruction, account_handles, signers)
}

/// Borrow-checked CPI passing `account_handles[i]` as `instruction.accounts[i]`. With
/// `MATCH_ADDRESSES` it fails with `InvalidArgument` where their addresses differ.
#[inline(always)]
fn invoke_signed_indexed<const MATCH_ADDRESSES: bool>(
    instruction: &::pinocchio::instruction::InstructionView,
    account_handles: &[crate::prelude::CpiHandle<'_>],
    signers: &[CpiSigner<'_, '_>],
) -> crate::prelude::Result<()> {
    let accounts_len = instruction.accounts.len();
    if accounts_len > crate::prelude::MAX_CPI_ACCOUNTS {
        return Err(crate::prelude::NaclacError::TooManyCpiAccounts.into());
    }
    if account_handles.len() < accounts_len {
        return Err(crate::prelude::NaclacError::NotEnoughAccountKeys.into());
    }

    let mut cpi_accounts_arr =
        [const { core::mem::MaybeUninit::<::pinocchio::cpi::CpiAccount>::uninit() };
            crate::prelude::MAX_CPI_ACCOUNTS];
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
    const { assert!(N <= crate::prelude::MAX_CPI_ACCOUNTS) };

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
