//! The System Program CPIs of the pinocchio runtime. The `_signed` functions are never inlined, so
//! a call with signers and one without share one copy.

use {
    super::create_plan::CreatePlan,
    crate::{
        cpi::CpiSigner,
        prelude::{CpiHandle, CpiHandleMut, Result},
    },
    ::pinocchio::instruction::InstructionAccount,
};

pub use ::pinocchio_system::ID;

pub fn transfer(from: CpiHandleMut<'_>, to: CpiHandleMut<'_>, lamports: u64) -> Result<()> {
    transfer_signed(from, to, lamports, &[])
}

/// Fails with `AccountBorrowFailed` without invoking if either account's data is borrowed.
#[inline(never)]
pub fn transfer_signed(
    from: CpiHandleMut<'_>,
    to: CpiHandleMut<'_>,
    lamports: u64,
    signers: &[CpiSigner<'_, '_>],
) -> Result<()> {
    let handles = [CpiHandle::from(from), CpiHandle::from(to)];
    let ix_accounts = [
        ::pinocchio::instruction::InstructionAccount::writable_signer(
            handles[0].info.view.address(),
        ),
        ::pinocchio::instruction::InstructionAccount::writable(handles[1].info.view.address()),
    ];
    let mut ix_data = [0u8; 12];
    ix_data[0] = 2; // system transfer discriminant
    ix_data[4..12].copy_from_slice(&lamports.to_le_bytes());

    crate::cpi::invoke_signed_pinocchio_paired_array_builtin(
        &ID,
        &ix_accounts,
        &handles,
        &ix_data,
        signers,
    )
}

/// Plain `CreateAccount` with no borrow check: fails with `AccountAlreadyInUse` if `to` already
/// holds lamports. See `create_account_checked_raw` for the checked, prefund-aware form.
///
/// # Safety
///
/// Neither account may have its data borrowed while the call runs: nothing here checks it.
#[inline(always)]
unsafe fn create_account_unchecked_raw(
    from: &::pinocchio::AccountView,
    to: &::pinocchio::AccountView,
    lamports: u64,
    space: u64,
    owner: &crate::prelude::Address,
    signer_seeds: &[::pinocchio::cpi::Signer],
) -> Result<()> {
    let plan = CreatePlan::plain(lamports);
    let (order, _) = plan.accounts(from, to);
    let ix_accounts = order.map(|account| InstructionAccount::writable_signer(account.address()));
    let ix_data = plan.data(space, crate::addr::address_bytes(owner));
    let cpi_accounts = order.map(::pinocchio::cpi::CpiAccount::from);

    // SAFETY: the caller guarantees that neither account is borrowed.
    unsafe {
        ::pinocchio::cpi::invoke_signed_unchecked(
            &::pinocchio::instruction::InstructionView {
                program_id: &ID,
                accounts: &ix_accounts,
                data: &ix_data,
            },
            &cpi_accounts,
            signer_seeds,
        );
    }

    Ok(())
}

/// Checked, prefund-aware creation: the instruction [`CreatePlan::new`] picks for `to`'s current
/// lamports, built as `pinocchio_system::instructions::{CreateAccount, CreateAccountAllowPrefund}`
/// build it. Fails with `AccountBorrowFailed`, without invoking, if any account it passes is
/// borrowed.
#[inline(always)]
fn create_account_checked_raw(
    from: &::pinocchio::AccountView,
    to: &::pinocchio::AccountView,
    lamports: u64,
    space: u64,
    owner: &crate::prelude::Address,
    signer_seeds: &[::pinocchio::cpi::Signer],
) -> Result<()> {
    let plan = CreatePlan::new(to.lamports(), lamports);
    let (order, count) = plan.accounts(from, to);
    if order[..count].iter().any(|account| account.is_borrowed()) {
        return Err(crate::prelude::ProgramError::AccountBorrowFailed);
    }

    let ix_accounts = order.map(|account| InstructionAccount::writable_signer(account.address()));
    let ix_data = plan.data(space, crate::addr::address_bytes(owner));
    let cpi_accounts = order.map(::pinocchio::cpi::CpiAccount::from);

    // SAFETY: every account passed was checked above to be unborrowed.
    unsafe {
        ::pinocchio::cpi::invoke_signed_unchecked(
            &::pinocchio::instruction::InstructionView {
                program_id: &ID,
                accounts: &ix_accounts[..count],
                data: &ix_data,
            },
            &cpi_accounts[..count],
            signer_seeds,
        );
    }

    Ok(())
}

/// [`create_account_signed_unchecked`] with no signers.
///
/// # Safety
///
/// Neither account may have its data borrowed while the call runs: nothing here checks it.
pub unsafe fn create_account_unchecked(
    from: CpiHandleMut<'_>,
    to: CpiHandleMut<'_>,
    program: CpiHandle<'_>,
    lamports: u64,
    space: u64,
    owner: &crate::prelude::Address,
) -> Result<()> {
    // SAFETY: the caller upholds this function's contract, which is the callee's.
    unsafe { create_account_signed_unchecked(from, to, program, lamports, space, owner, &[]) }
}

/// Plain `CreateAccount` with no borrow check and no prefund handling.
///
/// # Safety
///
/// Neither account may have its data borrowed while the call runs: nothing here checks it.
#[inline(never)]
pub unsafe fn create_account_signed_unchecked(
    from: CpiHandleMut<'_>,
    to: CpiHandleMut<'_>,
    _program: CpiHandle<'_>,
    lamports: u64,
    space: u64,
    owner: &crate::prelude::Address,
    signers: &[CpiSigner<'_, '_>],
) -> Result<()> {
    // SAFETY: the caller upholds this function's contract, which is the callee's.
    unsafe {
        create_account_unchecked_raw(
            &from.info.view,
            &to.info.view,
            lamports,
            space,
            owner,
            CpiSigner::as_pinocchio(signers),
        )
    }
}

pub fn create_account(
    from: CpiHandleMut<'_>,
    to: CpiHandleMut<'_>,
    program: CpiHandle<'_>,
    lamports: u64,
    space: u64,
    owner: &crate::prelude::Address,
) -> Result<()> {
    create_account_signed(from, to, program, lamports, space, owner, &[])
}

#[inline(never)]
pub fn create_account_signed(
    from: CpiHandleMut<'_>,
    to: CpiHandleMut<'_>,
    _program: CpiHandle<'_>,
    lamports: u64,
    space: u64,
    owner: &crate::prelude::Address,
    signers: &[CpiSigner<'_, '_>],
) -> Result<()> {
    create_account_checked_raw(
        &from.info.view,
        &to.info.view,
        lamports,
        space,
        owner,
        CpiSigner::as_pinocchio(signers),
    )
}

/// Checked, prefund-aware create for `#[derive(Accounts)]` `init` / `init_if_needed`.
pub fn create_account_checked_for_init(
    from: &::pinocchio::AccountView,
    to: &::pinocchio::AccountView,
    lamports: u64,
    space: u64,
    owner: &crate::prelude::Address,
    signers: &[CpiSigner<'_, '_>],
) -> Result<()> {
    create_account_checked_raw(
        from,
        to,
        lamports,
        space,
        owner,
        CpiSigner::as_pinocchio(signers),
    )
}

/// Plain `CreateAccount` for `init_unchecked`: no prefund handling and no borrow check.
///
/// # Safety
///
/// Neither account may have its data borrowed while the call runs: nothing here checks it.
pub unsafe fn create_account_unchecked_for_init(
    from: &::pinocchio::AccountView,
    to: &::pinocchio::AccountView,
    lamports: u64,
    space: u64,
    owner: &crate::prelude::Address,
    signers: &[CpiSigner<'_, '_>],
) -> Result<()> {
    // SAFETY: the caller upholds this function's contract, which is the callee's.
    unsafe {
        create_account_unchecked_raw(
            from,
            to,
            lamports,
            space,
            owner,
            CpiSigner::as_pinocchio(signers),
        )
    }
}

#[cfg(test)]
#[path = "../../tests/unit/system_program/pinocchio.rs"]
mod tests;
