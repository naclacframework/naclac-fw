//! The loader's account records, as both account cursors read them: their layout, the step to the
//! next one, the declared flag check, and the search for the instruction data behind them.

use {
    super::{
        header::{HEADER_EXECUTABLE, HEADER_NOT_DUP, HEADER_SIGNER, HEADER_WRITABLE},
        slots::NON_DUP_MARKER,
    },
    core::mem::size_of,
    pinocchio::account::{AccountView, RuntimeAccount, MAX_PERMITTED_DATA_INCREASE},
};

/// The room the runtime leaves behind each account's data. The proofs lay out records with less of
/// it, because the solver's work grows with every byte; the unit tests use the real amount.
pub(super) const ROOM_TO_GROW: usize = if cfg!(kani) {
    size_of::<u64>()
} else {
    MAX_PERMITTED_DATA_INCREASE
};

pub(super) const STATIC_ACCOUNT_DATA: usize = size_of::<RuntimeAccount>() + ROOM_TO_GROW;

pub(super) const BPF_ALIGN_OF_U128: usize = 8;

/// Returns the start of the record after the non-duplicate record `account`.
///
/// # Safety
///
/// `account` must be a non-duplicate record in the entrypoint input buffer.
#[inline(always)]
pub(super) unsafe fn next_record(account: *mut RuntimeAccount) -> *mut u8 {
    // `data_len` bytes follow the header, so the record size cannot overflow `usize`.
    let data_len = (*account).data_len as usize;
    let size = (size_of::<u64>() + STATIC_ACCOUNT_DATA).wrapping_add(data_len);
    let ptr = (account as *mut u8).add(size);
    ptr.add(ptr.addr().wrapping_neg() & (BPF_ALIGN_OF_U128 - 1))
}

/// Checks a declared slot's flags, reporting `ConstraintSigner`, `ConstraintMut`, then
/// `ConstraintExecutable`. An absent optional account, which is the program id, passes.
#[inline(always)]
pub(super) fn check_declared_flags(
    view: &AccountView,
    program_id: &crate::prelude::Address,
    slot: usize,
    expected: u32,
    mask: u32,
    optional: bool,
) -> Result<(), crate::prelude::ProgramError> {
    if optional && crate::prelude::Address::from_address_ref(view.address()) == program_id {
        return Ok(());
    }
    let mut actual = HEADER_NOT_DUP;
    if view.is_signer() {
        actual |= HEADER_SIGNER;
    }
    if view.is_writable() {
        actual |= HEADER_WRITABLE;
    }
    if view.executable() {
        actual |= HEADER_EXECUTABLE;
    }
    let missing = expected & !(actual & mask);
    if missing & HEADER_SIGNER != 0 {
        return Err(crate::error::NaclacError::ConstraintSigner.err(slot));
    }
    if missing & HEADER_WRITABLE != 0 {
        return Err(crate::error::NaclacError::ConstraintMut.err(slot));
    }
    if missing & HEADER_EXECUTABLE != 0 {
        return Err(crate::error::NaclacError::ConstraintExecutable.err(slot));
    }
    Ok(())
}

/// Returns a pointer to instruction data past all `num_accounts` records without building views.
///
/// # Safety
///
/// `input` must be the loader's raw input buffer and `num_accounts` must match `input[0..8]`. No
/// account data may be borrowed: a borrow overwrites the duplicate marker this walk reads.
#[inline(always)]
pub unsafe fn skip_accounts(input: *mut u8, num_accounts: usize) -> *mut u8 {
    let mut ptr = input.add(size_of::<u64>());

    for i in 0..num_accounts {
        let account = ptr as *mut RuntimeAccount;
        ptr = if i == 0 || (*account).borrow_state == NON_DUP_MARKER {
            next_record(account)
        } else {
            ptr.add(size_of::<u64>())
        };
    }

    ptr
}

/// Returns `(program_id, ix_data)` located after the serialized accounts region.
///
/// # Safety
///
/// `input` must be the loader's buffer; `num_accounts` must equal `*(input as *const u64)`. No
/// account data may be borrowed, as for [`skip_accounts`].
#[inline(always)]
pub unsafe fn parse_ix_context(
    input: *mut u8,
    num_accounts: usize,
) -> (&'static pinocchio::Address, &'static [u8]) {
    let mut ptr = skip_accounts(input, num_accounts);

    let ix_data_len = *(ptr as *const u64) as usize;
    ptr = ptr.add(size_of::<u64>());

    let ix_data: &'static [u8] = core::slice::from_raw_parts(ptr, ix_data_len);
    ptr = ptr.add(ix_data_len);

    let program_id: &'static pinocchio::Address = &*(ptr as *const pinocchio::Address);

    (program_id, ix_data)
}

#[cfg(kani)]
#[path = "../../kani/cursor/records.rs"]
mod kani_proofs;
