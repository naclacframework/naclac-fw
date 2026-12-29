//! `AccountCursor` for the `account-walk` feature, for chains without the runtime's account list:
//! it walks the loader's records and writes each account's view as it checks it, in one pass.

use {
    super::{
        duplicates::DuplicateSlots,
        header::HEADER_NOT_DUP,
        records::{check_declared_flags, next_record},
        slots::NON_DUP_MARKER,
    },
    core::mem::{size_of, MaybeUninit},
    pinocchio::account::{AccountView, RuntimeAccount},
};

/// Where an instruction's cursor finds its accounts: the loader's records, and room for a view of
/// each.
#[derive(Clone, Copy)]
pub struct AccountsRef {
    records: *mut u8,
    views: *mut AccountView,
}

/// What the entrypoint holds for an instruction's accounts: room for the views, `SLOTS` of them,
/// the most account entries any instruction of the program accepts.
pub struct AccountList<const SLOTS: usize> {
    views: [MaybeUninit<AccountView>; SLOTS],
}

impl<const SLOTS: usize> AccountList<SLOTS> {
    #[inline(always)]
    pub fn empty() -> Self {
        Self {
            views: [MaybeUninit::uninit(); SLOTS],
        }
    }

    /// The instruction's accounts.
    ///
    /// # Safety
    ///
    /// `input` must be the running instruction's own, as the loader placed it, with no account
    /// borrowed or resized yet, and a cursor must be given no more than `SLOTS` accounts. The
    /// result must not be used after `self` is gone.
    #[inline(always)]
    pub unsafe fn get(
        &mut self,
        input: *mut u8,
        _num_accounts: usize,
        _program_id: *const u8,
    ) -> AccountsRef {
        AccountsRef {
            records: input.add(size_of::<u64>()),
            views: self.views.as_mut_ptr() as *mut AccountView,
        }
    }
}

/// Cursor over the serialized account records.
///
/// A record starts with its duplicate marker, so a header compared with the marker included finds
/// a repeat: every path that reads a header as an account must compare the marker.
///
/// # Safety
///
/// Must be built from the running instruction's [`AccountList`], before any account is borrowed or
/// resized, and not outlive the invocation. It may be advanced fewer times than the instruction
/// has accounts, and no further.
pub struct AccountCursor {
    ptr: *mut u8,
    lookup: *mut AccountView,
    consumed: u8,
    /// Created on the first repeat.
    duplicate: Option<DuplicateSlots>,
    /// A repeat of the executing program id is an absent-optional sentinel, not a duplicate.
    program_id: &'static crate::prelude::Address,
}

impl AccountCursor {
    /// The views of the instruction's accounts, one per account, once a walk has passed them.
    #[inline(always)]
    pub fn views(accounts: AccountsRef) -> *const AccountView {
        accounts.views
    }

    /// # Safety
    ///
    /// See type-level safety notes.
    #[inline(always)]
    pub unsafe fn new(accounts: AccountsRef, program_id: &'static crate::prelude::Address) -> Self {
        Self {
            ptr: accounts.records,
            lookup: accounts.views,
            consumed: 0,
            duplicate: None,
            program_id,
        }
    }

    /// Writes the view of the current slot and moves to the next one.
    ///
    /// # Safety
    ///
    /// `consumed` must be less than the instruction's account count.
    #[inline(always)]
    unsafe fn put(&mut self, view: AccountView) {
        self.lookup.add(self.consumed as usize).write(view);
        self.consumed = self.consumed.wrapping_add(1);
    }

    /// Takes the full record at `ptr`, keeping its length in its padding, where
    /// `AccountView::resize()` reads it to check the growth limit.
    ///
    /// # Safety
    ///
    /// `ptr` must point at a non-duplicate record.
    #[inline(always)]
    unsafe fn take_non_dup(&mut self) -> AccountView {
        let account = self.ptr as *mut RuntimeAccount;
        (*account).padding = u32::to_le_bytes((*account).data_len as u32);
        self.ptr = next_record(account);
        let view = AccountView::new_unchecked(account);
        self.put(view);
        view
    }

    /// Takes the eight-byte record of a repeat of slot `original`, and records the pair unless the
    /// account is the program id.
    ///
    /// # Safety
    ///
    /// `ptr` must point at a duplicate record and `original` must be less than `consumed`.
    #[cold]
    #[inline(never)]
    unsafe fn take_dup(&mut self, original: u8) -> AccountView {
        let view = *self.lookup.add(original as usize);
        if !self.is_program(&view) {
            DuplicateSlots::record_in(&mut self.duplicate, self.consumed, original);
        }
        self.ptr = self.ptr.add(size_of::<u64>());
        self.put(view);
        view
    }

    #[inline(always)]
    fn is_program(&self, view: &AccountView) -> bool {
        crate::prelude::Address::from_address_ref(view.address()) == self.program_id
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
        if *(self.ptr as *const u32) & mask != expected {
            return false;
        }
        self.take_non_dup();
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
        let header = *(self.ptr as *const u32);
        if header & mask == expected {
            self.take_non_dup();
            return true;
        }
        let marker = header as u8;
        if marker == NON_DUP_MARKER {
            let view = AccountView::new_unchecked(self.ptr as *mut RuntimeAccount);
            if !self.is_program(&view) {
                return false;
            }
            self.take_non_dup();
            return true;
        }
        if marker >= self.consumed {
            return false;
        }
        let view = *self.lookup.add(marker as usize);
        if !self.is_program(&view) {
            return false;
        }
        self.ptr = self.ptr.add(size_of::<u64>());
        self.put(view);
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
        let header = *(self.ptr as *const u32);
        if header & mask == expected {
            self.take_non_dup();
            return true;
        }
        let marker = header as u8;
        if marker >= self.consumed {
            return false;
        }
        let view = *self.lookup.add(marker as usize);
        // A mask of the marker alone asks for nothing from the account repeated.
        let first = *(view.account_ptr() as *const u32);
        if (mask != HEADER_NOT_DUP && first & mask != expected) || view.is_writable() {
            return false;
        }
        self.ptr = self.ptr.add(size_of::<u64>());
        self.put(view);
        true
    }

    /// Walks `consumed..num_accounts` after the fast chain misses or leaves trailing accounts,
    /// validating `checks` (`(expected, mask, optional)`) and running [`DuplicateSlots::check`].
    /// Missing declared flags report `ConstraintSigner`, `ConstraintMut`, then
    /// `ConstraintExecutable`; an invalid duplicate marker reports `AccountBorrowFailed`.
    ///
    /// # Safety
    ///
    /// `num_accounts` must equal the instruction's account count, be at least `checks.len()`, and
    /// fit in the views. Slots before `consumed` must have passed the fast chain for `checks`.
    #[cold]
    #[inline(never)]
    pub unsafe fn finish_walk_slow(
        mut self,
        checks: &[(u32, u32, bool)],
        num_accounts: usize,
        mut_mask: &[u64; 4],
        unique_mask: &[u64; 4],
    ) -> Result<(), crate::prelude::ProgramError> {
        while (self.consumed as usize) < num_accounts {
            let slot = self.consumed as usize;
            let marker = *self.ptr;
            let view = if marker == NON_DUP_MARKER {
                self.take_non_dup()
            } else {
                if marker >= self.consumed {
                    return Err(crate::error::NaclacError::AccountBorrowFailed.err(slot));
                }
                self.take_dup(marker)
            };
            if let Some(&(expected, mask, optional)) = checks.get(slot) {
                check_declared_flags(&view, self.program_id, slot, expected, mask, optional)?;
            }
        }
        match &self.duplicate {
            Some(duplicates) => duplicates.check(mut_mask, unique_mask),
            None => Ok(()),
        }
    }
}

// SAFETY: Solana SBF is single-threaded, so the raw pointers never race across threads.
unsafe impl Send for AccountCursor {}
unsafe impl Sync for AccountCursor {}

#[cfg(test)]
#[path = "../../tests/unit/cursor/walk_cursor.rs"]
mod tests;

#[cfg(kani)]
#[path = "../../kani/cursor/walk_cursor.rs"]
mod kani_proofs;
