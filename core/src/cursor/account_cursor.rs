//! `AccountCursor`, which walks the loader's serialized account records on demand, and the
//! helpers that find the instruction data and program id behind them.

use {
    super::{
        duplicates::DuplicateSlots,
        header::{HEADER_EXECUTABLE, HEADER_NOT_DUP, HEADER_SIGNER, HEADER_WRITABLE},
        masks::mask_contains,
        slots::NON_DUP_MARKER,
    },
    core::mem::size_of,
    pinocchio::account::{AccountView, RuntimeAccount, MAX_PERMITTED_DATA_INCREASE},
};

const STATIC_ACCOUNT_DATA: usize = size_of::<RuntimeAccount>() + MAX_PERMITTED_DATA_INCREASE;

const BPF_ALIGN_OF_U128: usize = 8;

/// Returns the start of the record after the non-duplicate `account` at `ptr`.
///
/// # Safety
///
/// `ptr` must point at the non-duplicate record `account` in the entrypoint input buffer.
#[inline(always)]
unsafe fn next_record(ptr: *mut u8, account: *mut RuntimeAccount) -> *mut u8 {
    // `data_len` bytes follow the header, so the record size cannot overflow `usize`.
    let data_len = (*account).data_len as usize;
    let ptr = ptr.add((size_of::<u64>() + STATIC_ACCOUNT_DATA).wrapping_add(data_len));
    ptr.add(ptr.addr().wrapping_neg() & (BPF_ALIGN_OF_U128 - 1))
}

/// Cursor over the serialized instruction input buffer.
///
/// # Safety
///
/// Must be built from the entrypoint `input` pointer and not outlive the invocation.
/// `lookup` must point to `[AccountView; N]` with `N >= max(consumed + 1, max_dup_index + 1)`,
/// and `next()` must be called fewer than `num_accounts` times.
pub struct AccountCursor {
    ptr: *mut u8,
    lookup: *mut AccountView,
    consumed: u8,
    /// Created on the first non-sentinel repeat.
    duplicate: Option<DuplicateSlots>,
    /// Duplicates matching the executing program id are absent-optional sentinels, not recorded.
    program_id: &'static crate::prelude::Address,
}

impl AccountCursor {
    /// Creates a cursor at the accounts region right after the 8-byte `num_accounts` prefix.
    ///
    /// # Safety
    ///
    /// See type-level safety notes. `lookup` must hold at least `num_accounts` contiguous slots.
    #[inline(always)]
    pub unsafe fn new(
        input_ptr: *mut u8,
        lookup: *mut AccountView,
        program_id: &'static crate::prelude::Address,
    ) -> Self {
        Self {
            ptr: input_ptr.add(size_of::<u64>()),
            lookup,
            consumed: 0,
            duplicate: None,
            program_id,
        }
    }

    /// Consumes the non-duplicate record at `self.ptr` and writes its view to `lookup[consumed]`.
    ///
    /// # Safety
    ///
    /// `self.ptr` must point at a non-duplicate account record.
    #[inline(always)]
    unsafe fn take_non_dup(&mut self) -> AccountView {
        let account: *mut RuntimeAccount = self.ptr as *mut RuntimeAccount;
        // Save original data_len in padding so `AccountView::resize()` checks the growth limit.
        (*account).padding = u32::to_le_bytes((*account).data_len as u32);
        self.ptr = next_record(self.ptr, account);
        let view = AccountView::new_unchecked(account);
        *self.lookup.add(self.consumed as usize) = view;
        self.consumed = self.consumed.wrapping_add(1);
        view
    }

    /// Resolves duplicate marker `orig` and records it unless it aliases the program id sentinel.
    ///
    /// # Safety
    ///
    /// `self.ptr` must point at a duplicate record and `orig < consumed`.
    #[cold]
    #[inline(never)]
    unsafe fn take_dup(&mut self, orig: u8) -> AccountView {
        let view = *self.lookup.add(orig as usize);
        if crate::prelude::Address::from_address_ref(view.address()) != self.program_id {
            self.duplicate
                .get_or_insert_with(DuplicateSlots::default)
                .record(self.consumed, orig);
        }
        self.ptr = self.ptr.add(size_of::<u64>());
        *self.lookup.add(self.consumed as usize) = view;
        self.consumed = self.consumed.wrapping_add(1);
        view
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
        let header = *(self.ptr as *const u32);
        if header & mask == expected {
            self.take_non_dup();
            return true;
        }
        false
    }

    /// Like [`try_declared_fast`](AccountCursor::try_declared_fast), but also accepts an absent
    /// `Option` slot (address equal to `program_id`, duplicate or not) without flag checks.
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
            if crate::prelude::Address::from_address_ref(view.address()) != self.program_id {
                return false;
            }
            self.take_non_dup();
            return true;
        }
        if marker >= self.consumed {
            return false;
        }
        let view = *self.lookup.add(marker as usize);
        if crate::prelude::Address::from_address_ref(view.address()) != self.program_id {
            return false;
        }
        self.ptr = self.ptr.add(size_of::<u64>());
        *self.lookup.add(self.consumed as usize) = view;
        self.consumed = self.consumed.wrapping_add(1);
        true
    }

    /// Like [`try_declared_fast`](AccountCursor::try_declared_fast), but also accepts a duplicate
    /// aliasing a non-`mut_mask` slot with the required flags. Accepted duplicates are not
    /// recorded because a `dup` field is neither mutable nor unique.
    ///
    /// # Safety
    ///
    /// `consumed` must be below the instruction's account count (at most `MAX_ACCOUNT_ENTRIES`),
    /// no account may be borrowed yet, and `mut_mask` must match `finish_walk_slow`.
    #[inline(always)]
    pub unsafe fn try_declared_dup_fast(
        &mut self,
        expected: u32,
        mask: u32,
        mut_mask: &[u64; 4],
    ) -> bool {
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
        let aliased_header = *(view.account_ptr() as *const u32);
        if mask_contains(mut_mask, marker) || aliased_header & mask != expected {
            return false;
        }
        self.ptr = self.ptr.add(size_of::<u64>());
        *self.lookup.add(self.consumed as usize) = view;
        self.consumed = self.consumed.wrapping_add(1);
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
    /// fit in `lookup`. Slots before `consumed` must have passed the fast chain for `checks`.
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
                self.check_declared_flags(&view, slot, expected, mask, optional)?;
            }
        }
        match &self.duplicate {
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

    #[inline(always)]
    pub fn consumed(&self) -> u8 {
        self.consumed
    }

    #[inline(always)]
    pub fn duplicates(&self) -> Option<&DuplicateSlots> {
        self.duplicate.as_ref()
    }

    /// Walks `n` accounts into `lookup` and returns the slice plus any recorded duplicates.
    ///
    /// # Safety
    ///
    /// `n` must not exceed the remaining unread accounts.
    #[inline(always)]
    pub unsafe fn walk_n(&mut self, n: usize) -> (&[AccountView], Option<&DuplicateSlots>) {
        let start = self.consumed as usize;
        for _ in 0..n {
            self.next();
        }
        (
            core::slice::from_raw_parts(self.lookup.add(start), n),
            self.duplicate.as_ref(),
        )
    }

    /// Consumes the next account record, resolving duplicates via `lookup`, and returns its view.
    ///
    /// # Safety
    ///
    /// `consumed` must be less than the instruction's total `num_accounts`.
    #[inline(always)]
    pub unsafe fn next(&mut self) -> AccountView {
        // Slot 0 cannot be a duplicate, and runtime dup indices are always `< consumed`.
        let borrow_state = *self.ptr;
        if self.consumed == 0 || borrow_state == NON_DUP_MARKER {
            self.take_non_dup()
        } else {
            self.take_dup(borrow_state)
        }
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
            next_record(ptr, account)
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
