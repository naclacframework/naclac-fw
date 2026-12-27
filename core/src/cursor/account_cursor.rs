//! `AccountCursor`, which reads the runtime's list of account records, and the helpers that find
//! that list, the instruction data and the program id.

use {
    super::{
        duplicates::DuplicateSlots,
        header::{HEADER_EXECUTABLE, HEADER_NOT_DUP, HEADER_SIGNER, HEADER_WRITABLE},
        slots::NON_DUP_MARKER,
    },
    core::mem::size_of,
    pinocchio::account::{AccountView, RuntimeAccount, MAX_PERMITTED_DATA_INCREASE},
};

const STATIC_ACCOUNT_DATA: usize = size_of::<RuntimeAccount>() + MAX_PERMITTED_DATA_INCREASE;

const BPF_ALIGN_OF_U128: usize = 8;

/// Returns the start of the record after the non-duplicate record `account`.
///
/// # Safety
///
/// `account` must be a non-duplicate record in the entrypoint input buffer.
#[inline(always)]
unsafe fn next_record(account: *mut RuntimeAccount) -> *mut u8 {
    // `data_len` bytes follow the header, so the record size cannot overflow `usize`.
    let data_len = (*account).data_len as usize;
    let size = (size_of::<u64>() + STATIC_ACCOUNT_DATA).wrapping_add(data_len);
    let ptr = (account as *mut u8).add(size);
    ptr.add(ptr.addr().wrapping_neg() & (BPF_ALIGN_OF_U128 - 1))
}

/// The runtime's list of the instruction's accounts (SIMD-0449): one record address per account,
/// in order, at the first 8-byte boundary after the program id.
///
/// # Safety
///
/// `program_id` must point at the 32-byte program id in the loader's input buffer.
#[inline(always)]
pub unsafe fn account_list(program_id: *const u8) -> *const AccountView {
    let end = program_id.add(size_of::<crate::prelude::Address>());
    end.add(end.addr().wrapping_neg() & (BPF_ALIGN_OF_U128 - 1)) as *const AccountView
}

/// Cursor over the runtime's list of accounts.
///
/// A repeated account's entry is the address of its first record, whose header does not say that
/// it is repeated. The runtime writes the records in order, so an entry is a first occurrence
/// exactly when it is above every earlier one. That comparison is the only thing that finds a
/// repeat: every path must make it.
///
/// # Safety
///
/// Must be built from the [`account_list`] of the running instruction, before any account is
/// borrowed or resized, and not outlive the invocation.
pub struct AccountCursor {
    accounts: *const AccountView,
    /// The record of the last first occurrence, which is the highest so far. Null before any.
    last: *mut RuntimeAccount,
    consumed: u8,
    /// A repeat of the executing program id is an absent-optional sentinel, not a duplicate.
    program_id: &'static crate::prelude::Address,
}

impl AccountCursor {
    /// # Safety
    ///
    /// See type-level safety notes.
    #[inline(always)]
    pub unsafe fn new(
        accounts: *const AccountView,
        program_id: &'static crate::prelude::Address,
    ) -> Self {
        Self {
            accounts,
            last: core::ptr::null_mut(),
            consumed: 0,
            program_id,
        }
    }

    /// # Safety
    ///
    /// `consumed` must be less than the instruction's account count.
    #[inline(always)]
    unsafe fn entry(&self) -> *mut RuntimeAccount {
        let view = *self.accounts.add(self.consumed as usize);
        view.account_ptr() as *mut RuntimeAccount
    }

    #[inline(always)]
    fn is_first_occurrence(&self, account: *mut RuntimeAccount) -> bool {
        account.addr() > self.last.addr()
    }

    /// # Safety
    ///
    /// `account` must be the current entry and a first occurrence.
    #[inline(always)]
    unsafe fn take_first(&mut self, account: *mut RuntimeAccount) {
        // Save original data_len in padding so `AccountView::resize()` checks the growth limit.
        (*account).padding = u32::to_le_bytes((*account).data_len as u32);
        self.last = account;
        self.consumed = self.consumed.wrapping_add(1);
    }

    /// Whether the record has the flags `(expected, mask)` asks for.
    ///
    /// # Safety
    ///
    /// `account` must be a non-duplicate record.
    #[inline(always)]
    unsafe fn has_flags(account: *mut RuntimeAccount, expected: u32, mask: u32) -> bool {
        // Every record in the list has the non-duplicate marker, so a mask of the marker alone
        // asks for nothing.
        mask == HEADER_NOT_DUP || *(account as *const u32) & mask == expected
    }

    /// # Safety
    ///
    /// `account` must be a non-duplicate record.
    #[inline(always)]
    unsafe fn is_program(&self, account: *mut RuntimeAccount) -> bool {
        crate::prelude::Address::from_address_ref(&(*account).address) == self.program_id
    }

    /// Fast path for a declared field matching `(expected, mask)`. Returns `false` without
    /// advancing on a miss, so the caller must finish with
    /// [`finish_walk_slow`](AccountCursor::finish_walk_slow).
    ///
    /// # Safety
    ///
    /// `consumed` must be less than the instruction's account count.
    #[inline(always)]
    pub unsafe fn try_declared_fast(&mut self, expected: u32, mask: u32) -> bool {
        let account = self.entry();
        if !self.is_first_occurrence(account) || !Self::has_flags(account, expected, mask) {
            return false;
        }
        self.take_first(account);
        true
    }

    /// Like [`try_declared_fast`](AccountCursor::try_declared_fast), but also accepts an absent
    /// `Option` slot (address equal to `program_id`, repeated or not) without flag checks.
    ///
    /// # Safety
    ///
    /// `consumed` must be less than the instruction's account count.
    #[inline(always)]
    pub unsafe fn try_declared_optional_fast(&mut self, expected: u32, mask: u32) -> bool {
        let account = self.entry();
        let first = self.is_first_occurrence(account);
        let present = first && Self::has_flags(account, expected, mask);
        if !present && !self.is_program(account) {
            return false;
        }
        if first {
            self.take_first(account);
        } else {
            self.consumed = self.consumed.wrapping_add(1);
        }
        true
    }

    /// Like [`try_declared_fast`](AccountCursor::try_declared_fast), but also accepts a repeat of
    /// a non-writable account with the required flags. A mutable slot holds only a writable
    /// account, so such a repeat never aliases one. Accepted repeats are not recorded because a
    /// `dup` field is neither mutable nor unique.
    ///
    /// # Safety
    ///
    /// `consumed` must be less than the instruction's account count.
    #[inline(always)]
    pub unsafe fn try_declared_dup_fast(&mut self, expected: u32, mask: u32) -> bool {
        let account = self.entry();
        if !Self::has_flags(account, expected, mask) {
            return false;
        }
        if self.is_first_occurrence(account) {
            self.take_first(account);
            return true;
        }
        if (*account).is_writable != 0 {
            return false;
        }
        self.consumed = self.consumed.wrapping_add(1);
        true
    }

    /// The slot of the last first occurrence, or 0 when nothing was consumed.
    ///
    /// # Safety
    ///
    /// See type-level safety notes.
    #[inline(always)]
    unsafe fn last_slot(&self) -> usize {
        let mut slot = 0;
        while slot < self.consumed as usize
            && (*self.accounts.add(slot)).account_ptr() as *mut RuntimeAccount != self.last
        {
            slot += 1;
        }
        slot
    }

    /// Walks `consumed..num_accounts` after the fast chain misses or leaves trailing accounts,
    /// validating `checks` (`(expected, mask, optional)`) and running [`DuplicateSlots::check`].
    /// Missing declared flags report `ConstraintSigner`, `ConstraintMut`, then
    /// `ConstraintExecutable`; an invalid duplicate marker reports `AccountBorrowFailed`.
    ///
    /// # Safety
    ///
    /// `num_accounts` must equal the instruction's account count and be at least `checks.len()`.
    /// Slots before `consumed` must have passed the fast chain for `checks`.
    #[cold]
    #[inline(never)]
    pub unsafe fn finish_walk_slow(
        mut self,
        checks: &[(u32, u32, bool)],
        num_accounts: usize,
        mut_mask: &[u64; 4],
        unique_mask: &[u64; 4],
    ) -> Result<(), crate::prelude::ProgramError> {
        let mut duplicates: Option<DuplicateSlots> = None;
        let mut last_slot = self.last_slot();
        while (self.consumed as usize) < num_accounts {
            let slot = self.consumed as usize;
            let account = self.entry();
            if self.is_first_occurrence(account) {
                self.take_first(account);
                last_slot = slot;
            } else {
                // The records between the last first occurrence and this one are all repeats,
                // eight bytes each, and a repeat's record starts with its earlier slot.
                let repeats_before = slot - last_slot - 1;
                let marker = *next_record(self.last).add(repeats_before * size_of::<u64>());
                if marker as usize >= slot {
                    return Err(crate::error::NaclacError::AccountBorrowFailed.err(slot));
                }
                if !self.is_program(account) {
                    duplicates
                        .get_or_insert_with(DuplicateSlots::default)
                        .record(self.consumed, marker);
                }
                self.consumed = self.consumed.wrapping_add(1);
            }
            if let Some(&(expected, mask, optional)) = checks.get(slot) {
                let view = AccountView::new_unchecked(account);
                self.check_declared_flags(&view, slot, expected, mask, optional)?;
            }
        }
        match &duplicates {
            Some(duplicates) => duplicates.check(mut_mask, unique_mask),
            None => Ok(()),
        }
    }

    #[inline(always)]
    fn check_declared_flags(
        &self,
        view: &AccountView,
        slot: usize,
        expected: u32,
        mask: u32,
        optional: bool,
    ) -> Result<(), crate::prelude::ProgramError> {
        if optional && crate::prelude::Address::from_address_ref(view.address()) == self.program_id
        {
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
}

// SAFETY: Solana SBF is single-threaded, so the raw pointers never race across threads.
unsafe impl Send for AccountCursor {}
unsafe impl Sync for AccountCursor {}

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

#[cfg(test)]
#[path = "../../tests/unit/cursor/account_cursor.rs"]
mod tests;

#[cfg(kani)]
#[path = "../../kani/cursor/account_cursor.rs"]
mod kani_proofs;
