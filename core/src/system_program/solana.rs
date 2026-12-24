//! The System Program CPIs of the solana runtime. The `_signed` functions are never inlined, so
//! a call with signers and one without share one copy.

use {
    super::create_plan::CreatePlan,
    crate::{
        cpi::{
            stable::{invoke_signed_raw, StableAccountMeta, StableInstruction},
            CpiAccount, CpiSigner,
        },
        prelude::{CpiHandle, CpiHandleMut, Result},
    },
};

pub const ID: solana_address::Address = solana_address::Address::new_from_array([
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
]);

pub fn transfer(from: CpiHandleMut<'_>, to: CpiHandleMut<'_>, lamports: u64) -> Result<()> {
    transfer_signed(from, to, lamports, &[])
}

/// Hand-encoded `Transfer` to avoid `solana_system_interface`'s `Debug`-pulling serializer.
/// Must stay byte-identical to `solana_system_interface::instruction::transfer`.
#[inline(never)]
pub fn transfer_signed(
    from: CpiHandleMut<'_>,
    to: CpiHandleMut<'_>,
    lamports: u64,
    signers: &[CpiSigner<'_, '_>],
) -> Result<()> {
    let accounts = [
        CpiAccount {
            handle: CpiHandle::from(from),
            is_signer: true,
            is_writable: true,
        },
        CpiAccount {
            handle: CpiHandle::from(to),
            is_signer: false,
            is_writable: true,
        },
    ];
    crate::cpi::invoke_signed_builtin_slice(ID, &accounts, &transfer_data(lamports), signers)
}

/// `[Transfer discriminant (2): u32, lamports: u64]`, little-endian.
fn transfer_data(lamports: u64) -> [u8; 12] {
    let mut data = [0u8; 12];
    data[0..4].copy_from_slice(&2u32.to_le_bytes());
    data[4..12].copy_from_slice(&lamports.to_le_bytes());
    data
}

/// [`create_account_signed_unchecked`] with no signers.
///
/// # Safety
///
/// Neither account may have its data or lamports borrowed (a live `Ref` or `RefMut`) while the
/// call runs: nothing here checks it.
pub unsafe fn create_account_unchecked(
    from: CpiHandleMut<'_>,
    to: CpiHandleMut<'_>,
    program: CpiHandle<'_>,
    lamports: u64,
    space: u64,
    owner: &solana_address::Address,
) -> Result<()> {
    // SAFETY: the caller upholds this function's contract, which is the callee's.
    unsafe { create_account_signed_unchecked(from, to, program, lamports, space, owner, &[]) }
}

/// Plain `CreateAccount` with no borrow checks and no prefund handling: fails with
/// `AccountAlreadyInUse` if `to` already holds lamports. See `create_account_signed` for the
/// checked, prefund-aware form.
///
/// # Safety
///
/// Neither account may have its data or lamports borrowed (a live `Ref` or `RefMut`) while the
/// call runs: nothing here checks it.
#[inline(never)]
pub unsafe fn create_account_signed_unchecked(
    from: CpiHandleMut<'_>,
    to: CpiHandleMut<'_>,
    program: CpiHandle<'_>,
    lamports: u64,
    space: u64,
    owner: &solana_address::Address,
    signers: &[CpiSigner<'_, '_>],
) -> Result<()> {
    // The CPI requires the program account in infos, so reject a mismatched `program`.
    if program.info.address() != ID {
        return Err(crate::error::NaclacError::ProgramIdMismatch.into());
    }

    let plan = CreatePlan::plain(lamports);
    let (order, _) = plan.accounts(&from.info, &to.info);
    let accounts = order.map(|info| StableAccountMeta {
        pubkey: info.address(),
        is_signer: true,
        is_writable: true,
    });
    let ix_data = plan.data(space, owner.as_array());
    let instruction = StableInstruction::new(ID, &accounts, &ix_data);

    // SAFETY: the infos live only for this call, and the handles keep the accounts alive.
    let unchecked_accounts = unsafe {
        [
            from.info.to_lifetime(),
            to.info.to_lifetime(),
            program.info.to_lifetime(),
        ]
    };

    invoke_signed_raw(
        &instruction,
        &unchecked_accounts,
        CpiSigner::as_seed_slices(signers),
    )
}

pub fn create_account(
    from: CpiHandleMut<'_>,
    to: CpiHandleMut<'_>,
    program: CpiHandle<'_>,
    lamports: u64,
    space: u64,
    owner: &solana_address::Address,
) -> Result<()> {
    create_account_signed(from, to, program, lamports, space, owner, &[])
}

/// Checked, prefund-aware creation: the instruction [`CreatePlan::new`] picks for `to`'s current
/// lamports. Fails with `AccountBorrowFailed`, without invoking, if any account it passes has its
/// data or lamports borrowed.
#[inline(never)]
pub fn create_account_signed(
    from: CpiHandleMut<'_>,
    to: CpiHandleMut<'_>,
    _program: CpiHandle<'_>,
    lamports: u64,
    space: u64,
    owner: &solana_address::Address,
    signers: &[CpiSigner<'_, '_>],
) -> Result<()> {
    let current = **to
        .info
        .lamports
        .try_borrow()
        .map_err(|_| crate::prelude::ProgramError::AccountBorrowFailed)?;
    let plan = CreatePlan::new(current, lamports);
    let (order, count) = plan.accounts(&from.info, &to.info);

    for info in &order[..count] {
        drop(
            info.lamports
                .try_borrow_mut()
                .map_err(|_| crate::prelude::ProgramError::AccountBorrowFailed)?,
        );
        drop(
            info.data
                .try_borrow_mut()
                .map_err(|_| crate::prelude::ProgramError::AccountBorrowFailed)?,
        );
    }

    let accounts = order.map(|info| StableAccountMeta {
        pubkey: info.address(),
        is_signer: true,
        is_writable: true,
    });
    let ix_data = plan.data(space, owner.as_array());
    let instruction = StableInstruction::new(ID, &accounts[..count], &ix_data);

    // SAFETY: bitwise aliases of the passed accounts as `AccountInfo`, matching
    // `UncheckedAccountData`'s layout. `ManuallyDrop` leaves `Rc` counts unchanged, and neither
    // alias escapes this call.
    let infos = core::mem::ManuallyDrop::new(order.map(|info| unsafe {
        core::ptr::read(
            info.data_ref() as *const crate::prelude::UncheckedAccountData
                as *const solana_account_info::AccountInfo<'static>,
        )
    }));
    invoke_signed_raw(
        &instruction,
        &infos[..count],
        CpiSigner::as_seed_slices(signers),
    )
}

#[cfg(test)]
#[path = "../../tests/unit/system_program/solana.rs"]
mod tests;
