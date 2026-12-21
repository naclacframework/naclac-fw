//! The System Program CPIs of the solana runtime.

use crate::{
    cpi::{
        stable::{invoke_signed_raw, StableAccountMeta, StableInstruction},
        CpiAccount, CpiSigner,
    },
    prelude::{CpiHandle, CpiHandleMut, Result},
};

pub const ID: solana_address::Address = solana_address::Address::new_from_array([
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0,
]);

pub fn transfer(from: CpiHandleMut<'_>, to: CpiHandleMut<'_>, lamports: u64) -> Result<()> {
    transfer_signed(from, to, lamports, &[])
}

/// Hand-encoded `Transfer` to avoid `solana_system_interface`'s `Debug`-pulling serializer.
/// Must stay byte-identical to `solana_system_interface::instruction::transfer`.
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

pub fn create_account_unchecked(
    from: CpiHandleMut<'_>,
    to: CpiHandleMut<'_>,
    program: CpiHandle<'_>,
    lamports: u64,
    space: u64,
    owner: &solana_address::Address,
) -> Result<()> {
    create_account_signed_unchecked(from, to, program, lamports, space, owner, &[])
}

/// Plain `CreateAccount` with no prefund handling: fails with `AccountAlreadyInUse` if `to`
/// already holds lamports. See `create_account_signed` for the checked, prefund-aware form.
pub fn create_account_signed_unchecked(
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

    let stable_accounts = [
        StableAccountMeta {
            pubkey: from.info.address(),
            is_signer: true,
            is_writable: true,
        },
        StableAccountMeta {
            pubkey: to.info.address(),
            is_signer: true,
            is_writable: true,
        },
    ];

    let mut ix_data = [0u8; 52];
    ix_data[0..4].copy_from_slice(&0u32.to_le_bytes());
    ix_data[4..12].copy_from_slice(&lamports.to_le_bytes());
    ix_data[12..20].copy_from_slice(&space.to_le_bytes());
    ix_data[20..52].copy_from_slice(owner.as_ref());

    let stable_ix = StableInstruction::new(ID, &stable_accounts, &ix_data);

    let unchecked_accounts = unsafe {
        [
            from.info.to_lifetime(),
            to.info.to_lifetime(),
            program.info.to_lifetime(),
        ]
    };

    invoke_signed_raw(
        &stable_ix,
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

/// Checked creation: sends `CreateAccount` (0, `[from, to]`, `lamports`) when empty or
/// `CreateAccountAllowPrefund` (13, `[to, from]`, saturating shortfall). Must match
/// `solana_system_interface::instruction::SystemInstruction` byte-for-byte. Fails with
/// `AccountBorrowFailed` if either account's lamports or data is borrowed.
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
    let (discriminant, amount, first, second) = if current == 0 {
        (0u32, lamports, &from.info, &to.info)
    } else {
        (
            13u32,
            lamports.saturating_sub(current),
            &to.info,
            &from.info,
        )
    };

    for info in [first, second] {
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

    let accounts = [
        StableAccountMeta {
            pubkey: first.address(),
            is_signer: true,
            is_writable: true,
        },
        StableAccountMeta {
            pubkey: second.address(),
            is_signer: true,
            is_writable: true,
        },
    ];
    let mut ix_data = [0u8; 52];
    ix_data[0..4].copy_from_slice(&discriminant.to_le_bytes());
    ix_data[4..12].copy_from_slice(&amount.to_le_bytes());
    ix_data[12..20].copy_from_slice(&space.to_le_bytes());
    ix_data[20..52].copy_from_slice(owner.as_ref());
    let instruction = StableInstruction::new(ID, &accounts, &ix_data);

    // SAFETY: bitwise aliases of `first`/`second` as `AccountInfo`, matching
    // `UncheckedAccountData`'s layout. `ManuallyDrop` leaves `Rc` counts unchanged, and neither
    // alias escapes this call.
    let infos = core::mem::ManuallyDrop::new(unsafe {
        [
            core::ptr::read(
                first.data_ref() as *const crate::prelude::UncheckedAccountData
                    as *const solana_account_info::AccountInfo<'static>,
            ),
            core::ptr::read(
                second.data_ref() as *const crate::prelude::UncheckedAccountData
                    as *const solana_account_info::AccountInfo<'static>,
            ),
        ]
    });
    invoke_signed_raw(&instruction, &*infos, CpiSigner::as_seed_slices(signers))
}

#[cfg(test)]
#[path = "../../tests/unit/system_program/solana.rs"]
mod tests;
