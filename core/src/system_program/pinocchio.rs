//! The System Program CPIs of the pinocchio runtime.

use crate::{
    cpi::CpiSigner,
    prelude::{CpiHandle, CpiHandleMut, Result},
};

pub use ::pinocchio_system::ID;

pub fn transfer(from: CpiHandleMut<'_>, to: CpiHandleMut<'_>, lamports: u64) -> Result<()> {
    transfer_signed(from, to, lamports, &[])
}

/// Fails with `AccountBorrowFailed` without invoking if either account's data is borrowed.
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
#[inline(always)]
fn create_account_unchecked_raw(
    from: &::pinocchio::AccountView,
    to: &::pinocchio::AccountView,
    lamports: u64,
    space: u64,
    owner: &crate::prelude::Address,
    signer_seeds: &[::pinocchio::cpi::Signer],
) -> Result<()> {
    let ix_accounts = [
        ::pinocchio::instruction::InstructionAccount::writable_signer(from.address()),
        ::pinocchio::instruction::InstructionAccount::writable_signer(to.address()),
    ];
    let mut ix_data = [0u8; 52];
    ix_data[0..4].copy_from_slice(&0u32.to_le_bytes());
    ix_data[4..12].copy_from_slice(&lamports.to_le_bytes());
    ix_data[12..20].copy_from_slice(&space.to_le_bytes());
    ix_data[20..52].copy_from_slice(owner.as_ref());

    let instruction = ::pinocchio::instruction::InstructionView {
        program_id: &ID,
        accounts: &ix_accounts,
        data: &ix_data,
    };

    let cpi_accounts = [
        ::pinocchio::cpi::CpiAccount::from(from),
        ::pinocchio::cpi::CpiAccount::from(to),
    ];

    // SAFETY: Bypasses Pinocchio's runtime check, safe as caller validates borrows
    unsafe {
        ::pinocchio::cpi::invoke_signed_unchecked(&instruction, &cpi_accounts, signer_seeds);
    }

    Ok(())
}

/// Checked creation: sends `CreateAccount` (0, `[from, to]`, `lamports`) when empty or
/// `CreateAccountAllowPrefund` (13, `[to]` or `[to, from]` for shortfall). Must match
/// `pinocchio_system::instructions::{CreateAccount, CreateAccountAllowPrefund}` byte-for-byte.
/// Fails with `AccountBorrowFailed` if any passed account's data is borrowed.
#[inline(always)]
fn create_account_checked_raw(
    from: &::pinocchio::AccountView,
    to: &::pinocchio::AccountView,
    lamports: u64,
    space: u64,
    owner: &crate::prelude::Address,
    signer_seeds: &[::pinocchio::cpi::Signer],
) -> Result<()> {
    let (from, to) = (*from, *to);
    let current = to.lamports();
    let (discriminant, amount, first, second, account_count): (u32, u64, _, _, usize) =
        if current == 0 {
            if from.is_borrowed() | to.is_borrowed() {
                return Err(crate::prelude::ProgramError::AccountBorrowFailed);
            }
            (0, lamports, from, to, 2)
        } else {
            let shortfall = lamports.saturating_sub(current);
            if shortfall == 0 {
                if to.is_borrowed() {
                    return Err(crate::prelude::ProgramError::AccountBorrowFailed);
                }
                (13, 0, to, from, 1)
            } else {
                if to.is_borrowed() | from.is_borrowed() {
                    return Err(crate::prelude::ProgramError::AccountBorrowFailed);
                }
                (13, shortfall, to, from, 2)
            }
        };

    let ix_accounts = [
        ::pinocchio::instruction::InstructionAccount::writable_signer(first.address()),
        ::pinocchio::instruction::InstructionAccount::writable_signer(second.address()),
    ];
    let mut ix_data = [0u8; 52];
    ix_data[0..4].copy_from_slice(&discriminant.to_le_bytes());
    ix_data[4..12].copy_from_slice(&amount.to_le_bytes());
    ix_data[12..20].copy_from_slice(&space.to_le_bytes());
    ix_data[20..52].copy_from_slice(owner.as_ref());
    let cpi_accounts = [
        ::pinocchio::cpi::CpiAccount::from(&first),
        ::pinocchio::cpi::CpiAccount::from(&second),
    ];

    // SAFETY: `account_count` is 1 or 2, within both arrays, and borrows were checked above.
    unsafe {
        ::pinocchio::cpi::invoke_signed_unchecked(
            &::pinocchio::instruction::InstructionView {
                program_id: &ID,
                accounts: core::slice::from_raw_parts(ix_accounts.as_ptr(), account_count),
                data: &ix_data,
            },
            core::slice::from_raw_parts(cpi_accounts.as_ptr(), account_count),
            signer_seeds,
        );
    }

    Ok(())
}

pub fn create_account_unchecked(
    from: CpiHandleMut<'_>,
    to: CpiHandleMut<'_>,
    _program: CpiHandle<'_>,
    lamports: u64,
    space: u64,
    owner: &crate::prelude::Address,
) -> Result<()> {
    create_account_signed_unchecked(from, to, _program, lamports, space, owner, &[])
}

pub fn create_account_signed_unchecked(
    from: CpiHandleMut<'_>,
    to: CpiHandleMut<'_>,
    _program: CpiHandle<'_>,
    lamports: u64,
    space: u64,
    owner: &crate::prelude::Address,
    signers: &[CpiSigner<'_, '_>],
) -> Result<()> {
    create_account_unchecked_raw(
        &from.info.view,
        &to.info.view,
        lamports,
        space,
        owner,
        CpiSigner::as_pinocchio(signers),
    )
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

/// Plain `CreateAccount` for `init_unchecked`; skips prefund and borrow checks.
pub fn create_account_unchecked_for_init(
    from: &::pinocchio::AccountView,
    to: &::pinocchio::AccountView,
    lamports: u64,
    space: u64,
    owner: &crate::prelude::Address,
    signers: &[CpiSigner<'_, '_>],
) -> Result<()> {
    create_account_unchecked_raw(
        from,
        to,
        lamports,
        space,
        owner,
        CpiSigner::as_pinocchio(signers),
    )
}

#[cfg(test)]
#[path = "../../tests/unit/system_program/pinocchio.rs"]
mod tests;
