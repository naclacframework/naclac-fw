//! # Lazy Account Cursor
//!
//! [`AccountCursor`] yields [`AccountView`]s on demand so dispatch can
//! happen first: each instruction's pinocchio `load_and_validate` walks its
//! declared accounts through [`AccountCursor::try_declared_fast`] (one header
//! compare per account on the common path), for an `Option` field
//! [`AccountCursor::try_declared_optional_fast`], or, for a `dup` field,
//! [`AccountCursor::try_declared_dup_fast`], and
//! [`AccountCursor::finish_walk_slow`] takes over on the first miss or when
//! trailing accounts follow. A lookup array resolves duplicate account
//! references: when the BPF loader writes a dup index into `borrow_state`,
//! the cursor returns the earlier `AccountView` from `lookup[idx]`.
//!
//! This is a port of Anchor lang-v2's `cursor.rs`, adapted for naclac.
//!
//! ## Input buffer layout (from pinocchio entrypoint mod.rs)
//!
//! ```text
//! ┌─ 8 bytes (u64): number of accounts
//! ├─ For each account:
//! │   ├─ 1 byte: dup marker (0xFF = not dup, else = dup index)
//! │   ├─ If dup: 7 bytes padding (total 8 bytes per dup slot)
//! │   └─ If not dup:
//! │         ├─ 7 bytes: signer/writable/executable + 4 bytes padding
//! │         ├─ 32 bytes: address
//! │         ├─ 32 bytes: owner
//! │         ├─ 8 bytes: lamports (u64)
//! │         ├─ 8 bytes: data_len (u64)
//! │         ├─ data_len bytes: account data
//! │         ├─ MAX_PERMITTED_DATA_INCREASE bytes: resize buffer (10240)
//! │         ├─ alignment to 8 bytes
//! │         └─ 8 bytes: rent_epoch (u64)
//! ├─ 8 bytes (u64): instruction data length
//! ├─ instruction data bytes
//! └─ 32 bytes: program_id (Address)
//! ```

#[cfg(feature = "pinocchio")]
use core::mem::size_of;
#[cfg(feature = "pinocchio")]
use pinocchio::account::{AccountView, RuntimeAccount, MAX_PERMITTED_DATA_INCREASE};

/// Sentinel value indicating a non-duplicated account.
/// Any other value (0..=254) is the index of the earlier account it aliases.
pub const NON_DUP_MARKER: u8 = u8::MAX;

/// The most account entries one instruction can carry, duplicates included
/// (the loader's `MAX_ACCOUNTS_PER_INSTRUCTION`). Both runtimes reject an
/// instruction with more.
pub const MAX_ACCOUNT_ENTRIES: usize = 255;
const _: () = assert!(MAX_ACCOUNT_ENTRIES <= NON_DUP_MARKER as usize);

/// The lookup capacity of an Accounts struct that declares `declared`
/// accounts and a `Remaining` field with no `slots`: the smallest of 64, 128
/// and `MAX_ACCOUNT_ENTRIES` that leaves room for at least one remaining
/// account.
pub const fn default_lookup_slots(declared: usize) -> usize {
    if declared < 64 {
        64
    } else if declared < 128 {
        128
    } else {
        assert!(
            declared < MAX_ACCOUNT_ENTRIES,
            "Naclac Error: this Accounts struct declares so many accounts that its `Remaining` \
             field has no room. Reduce the declared accounts."
        );
        MAX_ACCOUNT_ENTRIES
    }
}

/// The lookup capacity of an Accounts struct that declares `declared` accounts
/// and a `Remaining` field with `slots`. Saturates, so an oversized `slots`
/// reaches the capacity assertion instead of overflowing.
pub const fn lookup_slots_with(declared: usize, slots: usize) -> usize {
    declared.saturating_add(slots)
}

/// The largest of `slots`, or 0 for none: the size of the program-wide lookup
/// array, which every instruction's `LOOKUP_SLOTS` must fit.
pub const fn max_lookup_slots(slots: &[usize]) -> usize {
    let mut max = 0;
    let mut index = 0;
    while index < slots.len() {
        if slots[index] > max {
            max = slots[index];
        }
        index += 1;
    }
    max
}

/// Whether `slot` is set in `mask`, where slot `s` is bit `s % 64` of word
/// `s / 64`.
#[inline(always)]
pub const fn mask_contains(mask: &[u64; 4], slot: u8) -> bool {
    (mask[(slot >> 6) as usize] >> (slot & 63)) & 1 != 0
}

#[cfg(feature = "pinocchio")]
const STATIC_ACCOUNT_DATA: usize = size_of::<RuntimeAccount>() + MAX_PERMITTED_DATA_INCREASE;

#[cfg(feature = "pinocchio")]
const BPF_ALIGN_OF_U128: usize = 8;

/// The start of the record after the non-duplicate account record `account`
/// that begins at `ptr`.
///
/// # Safety
///
/// `ptr` must point at the non-duplicate record `account` in the entrypoint
/// input buffer.
#[cfg(feature = "pinocchio")]
#[inline(always)]
unsafe fn next_record(ptr: *mut u8, account: *mut RuntimeAccount) -> *mut u8 {
    // The account's `data_len` bytes physically follow its header in the
    // input buffer, so the record size cannot overflow `usize`.
    let data_len = (*account).data_len as usize;
    let ptr = ptr.add((size_of::<u64>() + STATIC_ACCOUNT_DATA).wrapping_add(data_len));
    ptr.add(ptr.addr().wrapping_neg() & (BPF_ALIGN_OF_U128 - 1))
}

/// Cursor into the serialized instruction input buffer.
///
/// Advances a raw pointer past one account record per [`next`](AccountCursor::next)
/// call and uses a `lookup` array for dup resolution.
///
/// # Safety
///
/// Created from the runtime's `input` pointer (the single arg to
/// `extern "C" fn entrypoint(input: *mut u8)`). Must not outlive the
/// entrypoint invocation. Callers must ensure:
///
/// - `lookup` points to `[AccountView; N]` where `N >= max(consumed + 1,
///   max_dup_index + 1)`. In practice: a
///   `[MaybeUninit<AccountView>; MAX_ACCOUNT_ENTRIES]` allocated in the
///   dispatcher frame and passed as `*mut AccountView`.
/// - `next()` is called fewer than `num_accounts` times.
#[cfg(feature = "pinocchio")]
pub struct AccountCursor {
    /// Current position in the input buffer. Advances on each `next()`.
    ptr: *mut u8,

    /// Pointer to the caller's `[AccountView; N]` lookup array.
    /// Indexed by `consumed` on write and by the serialized dup index on read.
    lookup: *mut AccountView,

    /// Number of accounts yielded so far. Used both as the write index
    /// into `lookup` and as a runtime counter for bookkeeping.
    consumed: u8,

    /// Tracks accounts that are duplicates — lazily initialized on first dup.
    /// `None` for transactions with no duplicates (the common case).
    duplicate: Option<DuplicateSlots>,

    /// The executing program's id. An optional account slot that is absent
    /// holds this address, so duplicates resolving to it are not aliases of a
    /// real account and are never recorded in `duplicate`.
    program_id: &'static crate::prelude::Address,
}

/// The little-endian `u32` at the start of every non-duplicate serialized
/// account: `[dup marker, is_signer, is_writable, executable]`.
#[cfg(feature = "pinocchio")]
const HEADER_NOT_DUP: u32 = NON_DUP_MARKER as u32;
#[cfg(feature = "pinocchio")]
const HEADER_SIGNER: u32 = 1 << 8;
#[cfg(feature = "pinocchio")]
const HEADER_WRITABLE: u32 = 1 << 16;
#[cfg(feature = "pinocchio")]
const HEADER_EXECUTABLE: u32 = 1 << 24;

#[cfg(test)]
mod account_header_check_tests {
    use super::account_header_check;

    /// Builds the header word the runtime serializes for a non-duplicate
    /// account: `[0xFF, is_signer, is_writable, executable]`, little-endian.
    fn header(signer: bool, writable: bool, executable: bool) -> u32 {
        u32::from_le_bytes([0xFF, signer as u8, writable as u8, executable as u8])
    }

    #[test]
    fn accepts_exactly_the_headers_that_carry_the_required_flags() {
        for req in 0..8u8 {
            let (rs, rw, rx) = (req & 1 != 0, req & 2 != 0, req & 4 != 0);
            let (expected, mask) = account_header_check(rs, rw, rx);
            for have in 0..8u8 {
                let (hs, hw, hx) = (have & 1 != 0, have & 2 != 0, have & 4 != 0);
                let passes = header(hs, hw, hx) & mask == expected;
                let satisfies = (!rs || hs) && (!rw || hw) && (!rx || hx);
                assert!(passes == satisfies);
            }
        }
    }

    #[test]
    fn rejects_every_duplicate_marker() {
        let (expected, mask) = account_header_check(false, false, false);
        for marker in 0..u8::MAX {
            let dup = u32::from_le_bytes([marker, 1, 1, 1]);
            assert!(dup & mask != expected);
        }
    }
}

/// The `(expected, mask)` pair for [`AccountCursor::try_declared_fast`]: an
/// account passes the fast path when `header & mask == expected`, i.e. it is
/// not a duplicate and carries at least the required flags.
pub const fn account_header_check(signer: bool, writable: bool, executable: bool) -> (u32, u32) {
    let mut expected = NON_DUP_MARKER as u32;
    let mut mask = 0xFF;
    if signer {
        expected |= 1 << 8;
        mask |= 0xFF << 8;
    }
    if writable {
        expected |= 1 << 16;
        mask |= 0xFF << 16;
    }
    if executable {
        expected |= 1 << 24;
        mask |= 0xFF << 24;
    }
    (expected, mask)
}

#[cfg(feature = "pinocchio")]
impl AccountCursor {
    /// Create a fresh cursor at the start of the serialized accounts region.
    /// `input_ptr` must point at the 8-byte `num_accounts` length prefix
    /// (i.e. the runtime-provided `input` argument to entrypoint); the cursor
    /// advances past it internally.
    ///
    /// # Safety
    ///
    /// See type-level safety notes. `lookup` must be a valid pointer to at
    /// least `num_accounts` contiguous `AccountView` slots.
    #[inline(always)]
    pub unsafe fn new(
        input_ptr: *mut u8,
        lookup: *mut AccountView,
        program_id: &'static crate::prelude::Address,
    ) -> Self {
        Self {
            // Skip the 8-byte num_accounts prefix — accounts start right after.
            ptr: input_ptr.add(size_of::<u64>()),
            lookup,
            consumed: 0,
            duplicate: None,
            program_id,
        }
    }

    /// Advances past the non-duplicate account record at `self.ptr` and
    /// stores its view at `lookup[consumed]`.
    ///
    /// # Safety
    ///
    /// `self.ptr` must point at a non-duplicate account record.
    #[inline(always)]
    unsafe fn take_non_dup(&mut self) -> AccountView {
        let account: *mut RuntimeAccount = self.ptr as *mut RuntimeAccount;
        // Store the original data_len in the padding slot so
        // `AccountView::resize()` can enforce MAX_PERMITTED_DATA_INCREASE.
        (*account).padding = u32::to_le_bytes((*account).data_len as u32);
        self.ptr = next_record(self.ptr, account);
        let view = AccountView::new_unchecked(account);
        *self.lookup.add(self.consumed as usize) = view;
        self.consumed = self.consumed.wrapping_add(1);
        view
    }

    /// Resolves the duplicate record at `self.ptr`, whose marker is `orig`,
    /// to the earlier view it aliases, and records the pair in `duplicate`
    /// unless that view is the program's own address (an absent optional
    /// slot's sentinel).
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

    /// Fast path for the next declared field, whose required flags are
    /// encoded in `(expected, mask)` (see [`account_header_check`]): when the
    /// account is a non-duplicate carrying at least those flags, consumes it
    /// with a single compare, stores its view at `lookup[consumed]` and
    /// returns `true`. Otherwise consumes nothing and returns `false`; the
    /// caller must then finish the walk with
    /// [`finish_walk_slow`](AccountCursor::finish_walk_slow).
    ///
    /// # Safety
    ///
    /// Must not be called once `consumed` has reached the instruction's
    /// account count.
    #[inline(always)]
    pub unsafe fn try_declared_fast(&mut self, expected: u32, mask: u32) -> bool {
        let header = *(self.ptr as *const u32);
        if header & mask == expected {
            self.take_non_dup();
            return true;
        }
        false
    }

    /// [`try_declared_fast`](AccountCursor::try_declared_fast) for an
    /// `Option` field: also consumes an absent slot, the executing program's
    /// own address, whether it is a first-seen record or a duplicate of an
    /// earlier slot holding that address. An absent slot needs no flag, and
    /// `finish_walk_slow` accepts it the same way. Every other record that
    /// misses the flag check consumes nothing and returns `false`.
    ///
    /// # Safety
    ///
    /// Must not be called once `consumed` has reached the instruction's
    /// account count.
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

    /// [`try_declared_fast`](AccountCursor::try_declared_fast) for a `dup`
    /// field: also consumes a duplicate record, when it points at an earlier
    /// slot that is not set in `mut_mask` and whose account carries the
    /// required flags. Every other record consumes nothing and returns
    /// `false`, leaving [`finish_walk_slow`](AccountCursor::finish_walk_slow)
    /// to accept it or report it. A duplicate accepted here is not recorded:
    /// neither of its slots can be in the masks `finish_walk_slow` checks,
    /// because a `dup` field is neither mutable nor unique.
    ///
    /// # Safety
    ///
    /// Must not be called once `consumed` has reached the instruction's
    /// account count, which must be at most [`MAX_ACCOUNT_ENTRIES`], and no
    /// account may be borrowed yet. `mut_mask` is the `MUT_MASK` that
    /// `finish_walk_slow` receives.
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

    /// Completes the account walk after the fast chain
    /// ([`try_declared_fast`](AccountCursor::try_declared_fast) and
    /// [`try_declared_dup_fast`](AccountCursor::try_declared_dup_fast)) either
    /// missed or left trailing accounts, so that `lookup[..num_accounts]`
    /// holds every account's view when this returns `Ok`:
    ///
    /// 1. Walks every slot from `consumed` to `num_accounts`, resolving
    ///    duplicates (`AccountBorrowFailed` for that slot's index if a
    ///    duplicate marker does not point at an earlier slot). A slot below
    ///    `checks.len()` is a declared field whose `checks[slot]` is
    ///    `(expected, mask, optional)`: an absent `optional` slot (address
    ///    equal to the program id) is accepted without any flag requirement,
    ///    and otherwise `ConstraintSigner`, `ConstraintMut` or
    ///    `ConstraintExecutable` (in that order of precedence) is returned for
    ///    the slot's index when a required flag is missing.
    /// 2. Applies [`DuplicateSlots::check`] with `mut_mask` and `unique_mask`
    ///    to the duplicates recorded during the walk.
    ///
    /// A walk that never reaches this function has no duplicate to reject: the
    /// fast chain only accepts non-duplicates and the duplicates
    /// `try_declared_dup_fast` allows. Takes the cursor by value so the
    /// caller's cursor never has its address taken and can stay in registers.
    ///
    /// # Safety
    ///
    /// `num_accounts` must be the instruction's account count, at least
    /// `checks.len()` and at most the `lookup` capacity; and every slot before
    /// `consumed` must have been accepted by the fast chain as a declared
    /// field of the same `checks`.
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

    /// Checks a declared field's account `view` at index `slot` against its
    /// `(expected, mask, optional)` requirement; see
    /// [`finish_walk_slow`](AccountCursor::finish_walk_slow).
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

    /// Number of accounts yielded from this cursor so far.
    #[inline(always)]
    pub fn consumed(&self) -> u8 {
        self.consumed
    }

    /// The duplicates recorded so far, if any.
    #[inline(always)]
    pub fn duplicates(&self) -> Option<&DuplicateSlots> {
        self.duplicate.as_ref()
    }

    /// Walk N accounts in a tight loop, storing views in the lookup array.
    /// Returns a slice of the walked views.
    ///
    /// This runs all the pointer math first, before any validation logic,
    /// so LLVM can vectorize/optimize the walk loop.
    ///
    /// # Safety
    ///
    /// Caller must ensure `n` does not exceed the remaining unread accounts.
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

    /// Advance past one account record and return its [`AccountView`].
    ///
    /// Handles both non-duplicated accounts (walks past the record header +
    /// data + padding) and duplicated accounts (reads the earlier view from
    /// `lookup`). Also writes the resolved view back into `lookup[consumed]`
    /// so future dup references resolve correctly.
    ///
    /// # Safety
    ///
    /// Must not be called if `consumed` has already reached the transaction's
    /// total `num_accounts`. The caller (dispatcher or remaining_accounts walk)
    /// is responsible for bounds-checking upfront.
    #[inline(always)]
    pub unsafe fn next(&mut self) -> AccountView {
        // The first account (consumed == 0) can never be a duplicate; the
        // runtime only emits dup indices strictly less than `consumed`, so the
        // referenced slot is always already populated.
        let borrow_state = *self.ptr;
        if self.consumed == 0 || borrow_state == NON_DUP_MARKER {
            self.take_non_dup()
        } else {
            self.take_dup(borrow_state)
        }
    }
}

// SAFETY: The cursor contains raw pointers into the BPF input buffer.
// Solana's single-threaded SBF execution model means there is no concurrent
// access; Send/Sync are safe within the transaction lifetime.
#[cfg(feature = "pinocchio")]
unsafe impl Send for AccountCursor {}
#[cfg(feature = "pinocchio")]
unsafe impl Sync for AccountCursor {}

// ─────────────────────────────────────────────────────────────────────────────
// Input buffer navigation helpers
// ─────────────────────────────────────────────────────────────────────────────

/// Walk past all `num_accounts` account records in the input buffer without
/// building `AccountView`s, returning a pointer to the first byte of the
/// instruction-data section.
///
/// This is used by the dispatcher to locate `ix_data` (and thus the
/// discriminator) **before** constructing the per-arm `AccountCursor`.
///
/// # Safety
///
/// `input` must be the raw BPF entrypoint input buffer (as provided by the
/// loader). `num_accounts` must match the value at `input[0..8]`.
#[cfg(feature = "pinocchio")]
#[inline(always)]
pub unsafe fn skip_accounts(input: *mut u8, num_accounts: usize) -> *mut u8 {
    // Skip the 8-byte num_accounts prefix.
    let mut ptr = input.add(size_of::<u64>());

    for i in 0..num_accounts {
        let account: *mut RuntimeAccount = ptr as *mut RuntimeAccount;
        // Always advance 8 bytes (covers the first 8 bytes of every slot).
        ptr = ptr.add(size_of::<u64>());

        // First slot can never be dup; for subsequent slots check the marker.
        let borrow_state = (*account).borrow_state;
        if i == 0 || borrow_state == NON_DUP_MARKER {
            // Non-dup: advance past static header + variable data + alignment.
            let data_len = (*account).data_len as usize;
            ptr = ptr.add(STATIC_ACCOUNT_DATA);
            ptr = ptr.add(data_len);
            // Align to 8 bytes.
            let addr = ptr.addr();
            let aligned = (addr + (BPF_ALIGN_OF_U128 - 1)) & !(BPF_ALIGN_OF_U128 - 1);
            ptr = ptr.add(aligned - addr);
        }
        // Dup slot: the 8 bytes already advanced above is the entire record.
    }

    ptr
}

/// Parse the instruction context from the raw BPF input buffer.
///
/// Returns `(program_id, ix_data)` by locating them after the accounts section.
/// This is called once at entrypoint entry to get the discriminator, before
/// the per-arm cursor is constructed.
///
/// # Safety
///
/// `input` must be the valid BPF entrypoint buffer. `num_accounts` must equal
/// `*(input as *const u64)`.
#[cfg(feature = "pinocchio")]
#[inline(always)]
pub unsafe fn parse_ix_context(
    input: *mut u8,
    num_accounts: usize,
) -> Result<(&'static pinocchio::Address, &'static [u8]), pinocchio::error::ProgramError> {
    // Walk past all accounts to find the ix_data section.
    let mut ptr = skip_accounts(input, num_accounts);

    // Read ix_data_len (8 bytes, little-endian u64).
    let ix_data_len = *(ptr as *const u64) as usize;
    ptr = ptr.add(size_of::<u64>());

    // Slice the instruction data.
    let ix_data: &'static [u8] = core::slice::from_raw_parts(ptr, ix_data_len);
    ptr = ptr.add(ix_data_len);

    // Read the program_id (32 bytes, at the very end of the buffer).
    let program_id: &'static pinocchio::Address = &*(ptr as *const pinocchio::Address);

    Ok((program_id, ix_data))
}

/// The error for an instruction whose account count is outside the range its
/// accounts struct accepts, `declared..=LOOKUP_SLOTS`: `NotEnoughAccountKeys`
/// below `declared`, otherwise `TooManyAccountEntries`.
#[cold]
#[inline(never)]
pub fn account_count_error(num_accounts: usize, declared: usize) -> crate::prelude::ProgramError {
    if num_accounts < declared {
        crate::error::NaclacError::NotEnoughAccountKeys.err(0)
    } else {
        crate::error::NaclacError::TooManyAccountEntries.err(0)
    }
}

// Helper for building MUT_MASK at compile time
pub const fn mut_mask_set_bit(mut mask: [u64; 4], bit: usize) -> [u64; 4] {
    mask[bit / 64] |= 1u64 << (bit % 64);
    mask
}

// ─────────────────────────────────────────────────────────────────────────────
// AccountBitvec — 256-bit bitvec for duplicate tracking
// ─────────────────────────────────────────────────────────────────────────────

/// A 256-bit bitvec used to track duplicate and mutable accounts.
///
/// Does not derive `Copy` to avoid accidental large stack moves.
#[derive(Default, Clone)]
pub struct AccountBitvec {
    data: [u64; 4],
}

impl AccountBitvec {
    #[inline]
    pub fn get(&self, index: u8) -> bool {
        let index = index as usize;
        let arr_index = index / 64;
        let bit_index = index % 64;
        (self.data[arr_index] >> bit_index) & 1 == 1
    }

    #[inline]
    pub fn set(&mut self, index: u8) {
        let index = index as usize;
        let arr_index = index / 64;
        let bit_index = index % 64;
        self.data[arr_index] |= 1 << bit_index;
    }

    #[inline]
    pub fn clear(&mut self, index: u8) {
        let index = index as usize;
        self.data[index / 64] &= !(1 << (index % 64));
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        (self.data[0] | self.data[1] | self.data[2] | self.data[3]) == 0
    }

    /// Returns `true` iff any bit set in `self` is also set in `mask`.
    /// Used to check if a trailing account's dup index resolves to a
    /// declared mutable slot — catches aliasing across remaining_accounts.
    #[inline]
    pub fn intersects(&self, mask: &[u64; 4]) -> bool {
        (self.data[0] & mask[0])
            | (self.data[1] & mask[1])
            | (self.data[2] & mask[2])
            | (self.data[3] & mask[3])
            != 0
    }

    /// The lowest slot set in both `self` and `mask`, or `None` when they are
    /// disjoint. Must agree with [`intersects`](AccountBitvec::intersects):
    /// `Some` exactly when `intersects` is `true`.
    #[inline]
    pub fn first_intersection(&self, mask: &[u64; 4]) -> Option<usize> {
        let mut word = 0;
        while word < 4 {
            let both = self.data[word] & mask[word];
            if both != 0 {
                return Some(word * 64 + both.trailing_zeros() as usize);
            }
            word += 1;
        }
        None
    }
}

/// The slots of an instruction's account list that repeat one account. Both
/// runtimes record every repeat here, except a repeat of the executing
/// program's own address: that address is an absent optional account's
/// sentinel, so it is not an alias of a real account.
#[derive(Default, Clone)]
pub struct DuplicateSlots {
    /// Both slots of every repeat.
    involved: AccountBitvec,
    /// The later slot of every repeat.
    repeats: AccountBitvec,
}

impl DuplicateSlots {
    /// Records that slot `later` repeats the account of slot `earlier`.
    #[inline]
    pub fn record(&mut self, later: u8, earlier: u8) {
        self.involved.set(later);
        self.involved.set(earlier);
        self.repeats.set(later);
    }

    /// Whether `slot` is part of a recorded repeat, as the repeating slot or
    /// as the slot it repeats.
    #[inline]
    pub fn involves(&self, slot: u8) -> bool {
        self.involved.get(slot)
    }

    /// Removes `slot` from every recorded repeat. Only correct for a slot
    /// whose account is the one shared by all of its repeats (an absent
    /// optional account's sentinel), since the other slots of a repeat are
    /// left recorded.
    #[inline]
    pub fn forget(&mut self, slot: u8) {
        self.involved.clear(slot);
        self.repeats.clear(slot);
    }

    /// Whether no repeat is recorded.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.involved.is_empty()
    }

    /// Rejects a repeat that involves a slot of `mut_mask`, with
    /// `ConstraintDuplicateMutableAccount` at the lowest such slot, then a
    /// repeat whose later slot is in `unique_mask`, with
    /// `ConstraintDuplicateAccount` at the lowest such slot.
    pub fn check(
        &self,
        mut_mask: &[u64; 4],
        unique_mask: &[u64; 4],
    ) -> Result<(), crate::prelude::ProgramError> {
        if let Some(slot) = self.involved.first_intersection(mut_mask) {
            return Err(crate::error::NaclacError::ConstraintDuplicateMutableAccount.err(slot));
        }
        if let Some(slot) = self.repeats.first_intersection(unique_mask) {
            return Err(crate::error::NaclacError::ConstraintDuplicateAccount.err(slot));
        }
        Ok(())
    }
}

#[cfg(test)]
mod duplicate_slots_tests {
    use {
        super::{mut_mask_set_bit, DuplicateSlots},
        crate::error::NaclacError,
    };

    fn mask_of(slots: &[usize]) -> [u64; 4] {
        slots
            .iter()
            .fold([0u64; 4], |mask, &slot| mut_mask_set_bit(mask, slot))
    }

    fn repeat(later: u8, earlier: u8) -> DuplicateSlots {
        let mut duplicates = DuplicateSlots::default();
        duplicates.record(later, earlier);
        duplicates
    }

    #[test]
    fn a_repeat_on_a_marked_slot_of_read_only_accounts_is_accepted() {
        assert!(repeat(3, 1)
            .check(&mask_of(&[0]), &mask_of(&[0, 1, 2]))
            .is_ok());
    }

    #[test]
    fn a_repeat_on_an_unmarked_slot_is_reported_at_the_later_slot() {
        let result = repeat(3, 1).check(&mask_of(&[0]), &mask_of(&[0, 1, 2, 3]));
        assert!(result == Err(NaclacError::ConstraintDuplicateAccount.err(3)));
    }

    #[test]
    fn only_the_later_slot_needs_a_marker() {
        assert!(repeat(3, 1).check(&[0u64; 4], &mask_of(&[1])).is_ok());
    }

    #[test]
    fn a_mutable_slot_wins_over_an_unmarked_repeat_on_either_side() {
        let unique = mask_of(&[0, 1, 2, 3]);
        let result = repeat(3, 1).check(&mask_of(&[1]), &unique);
        assert!(result == Err(NaclacError::ConstraintDuplicateMutableAccount.err(1)));
        let result = repeat(3, 1).check(&mask_of(&[3]), &unique);
        assert!(result == Err(NaclacError::ConstraintDuplicateMutableAccount.err(3)));
    }

    #[test]
    fn forgetting_every_slot_of_a_repeat_empties_the_record() {
        let mut duplicates = repeat(3, 1);
        assert!(duplicates.involves(1) && duplicates.involves(3) && !duplicates.is_empty());
        duplicates.forget(1);
        duplicates.forget(3);
        assert!(duplicates.is_empty());
        assert!(duplicates
            .check(&mask_of(&[1, 3]), &mask_of(&[1, 3]))
            .is_ok());
    }

    #[test]
    fn a_trailing_repeat_of_a_read_only_slot_is_accepted() {
        assert!(repeat(9, 1)
            .check(&mask_of(&[0]), &mask_of(&[0, 1, 2]))
            .is_ok());
    }

    #[test]
    fn a_trailing_repeat_of_a_mutable_slot_is_rejected() {
        let result = repeat(9, 0).check(&mask_of(&[0]), &mask_of(&[0, 1, 2]));
        assert!(result == Err(NaclacError::ConstraintDuplicateMutableAccount.err(0)));
    }
}

#[cfg(test)]
mod account_bitvec_tests {
    use super::AccountBitvec;

    fn mask_of(slots: &[usize]) -> [u64; 4] {
        let mut mask = [0u64; 4];
        for &slot in slots {
            mask[slot / 64] |= 1u64 << (slot % 64);
        }
        mask
    }

    fn bitvec_of(slots: &[u8]) -> AccountBitvec {
        let mut bv = AccountBitvec::default();
        for &slot in slots {
            bv.set(slot);
        }
        bv
    }

    #[test]
    fn disjoint_sets_have_no_first_intersection() {
        let bv = bitvec_of(&[1, 70, 200]);
        assert_eq!(bv.first_intersection(&mask_of(&[0, 2, 71, 255])), None);
        assert_eq!(
            AccountBitvec::default().first_intersection(&mask_of(&[0, 1])),
            None
        );
        assert_eq!(bv.first_intersection(&[0u64; 4]), None);
    }

    #[test]
    fn reports_the_lowest_shared_slot() {
        let bv = bitvec_of(&[3, 9, 70, 200]);
        assert_eq!(bv.first_intersection(&mask_of(&[9, 70, 200])), Some(9));
        assert_eq!(bv.first_intersection(&mask_of(&[70, 200])), Some(70));
        assert_eq!(bv.first_intersection(&mask_of(&[200])), Some(200));
    }

    #[test]
    fn ignores_set_slots_that_are_not_in_the_mask() {
        let bv = bitvec_of(&[0, 1, 2]);
        assert_eq!(bv.first_intersection(&mask_of(&[2, 64])), Some(2));
    }

    #[test]
    fn covers_word_boundaries() {
        for slot in [0u8, 63, 64, 127, 128, 191, 192, 255] {
            let bv = bitvec_of(&[slot]);
            assert_eq!(
                bv.first_intersection(&mask_of(&[slot as usize])),
                Some(slot as usize)
            );
        }
    }

    #[test]
    fn agrees_with_intersects_for_every_single_slot_pair() {
        for set_slot in 0..=255u8 {
            let bv = bitvec_of(&[set_slot]);
            for mask_slot in 0..=255usize {
                let mask = mask_of(&[mask_slot]);
                assert_eq!(bv.first_intersection(&mask).is_some(), bv.intersects(&mask));
            }
        }
    }
}

#[cfg(test)]
mod mask_contains_tests {
    use super::{mask_contains, mut_mask_set_bit};

    #[test]
    fn reports_exactly_the_slots_set_in_the_mask() {
        for set in 0..=255usize {
            let mask = mut_mask_set_bit([0u64; 4], set);
            for slot in 0..=255u8 {
                assert!(mask_contains(&mask, slot) == (slot as usize == set));
            }
        }
    }
}

#[cfg(all(test, feature = "pinocchio"))]
mod dup_fast_tests {
    use {
        super::{
            account_header_check, mut_mask_set_bit, AccountCursor, MAX_ACCOUNT_ENTRIES,
            NON_DUP_MARKER, STATIC_ACCOUNT_DATA,
        },
        alloc::{boxed::Box, vec, vec::Vec},
        core::mem::{size_of, MaybeUninit},
        pinocchio::account::AccountView,
    };

    const RECORD_WORDS: usize = (size_of::<u64>() + STATIC_ACCOUNT_DATA) / size_of::<u64>();
    const _: () =
        assert!(RECORD_WORDS * size_of::<u64>() == size_of::<u64>() + STATIC_ACCOUNT_DATA);

    fn input_with_trailing_dup(non_dup: usize, dup_of: u8) -> Vec<u64> {
        let words = 1 + non_dup * RECORD_WORDS + 1;
        let mut input = vec![0u64; words];
        input[0] = (non_dup + 1) as u64;
        for account in 0..non_dup {
            input[1 + account * RECORD_WORDS] = NON_DUP_MARKER as u64;
        }
        input[words - 1] = dup_of as u64;
        input
    }

    /// Walks `dup_of + 1` read-only accounts, then offers the fast dup path a
    /// duplicate of slot `dup_of` against a `MUT_MASK` holding `mut_slots`,
    /// returning whether it consumed the duplicate.
    fn dup_fast_accepts(dup_of: u8, mut_slots: &[usize]) -> bool {
        let non_dup = dup_of as usize + 1;
        let mut input = input_with_trailing_dup(non_dup, dup_of);
        let mut lookup = vec![MaybeUninit::<AccountView>::uninit(); MAX_ACCOUNT_ENTRIES];
        let program_id: &'static crate::prelude::Address =
            Box::leak(Box::<crate::prelude::Address>::default());
        let mut_mask = mut_slots
            .iter()
            .fold([0u64; 4], |mask, &slot| mut_mask_set_bit(mask, slot));
        let (expected, mask) = account_header_check(false, false, false);
        unsafe {
            let mut cursor = AccountCursor::new(
                input.as_mut_ptr() as *mut u8,
                lookup.as_mut_ptr() as *mut AccountView,
                program_id,
            );
            for _ in 0..non_dup {
                assert!(cursor.try_declared_fast(expected, mask));
            }
            let accepted = cursor.try_declared_dup_fast(expected, mask, &mut_mask);
            assert!(cursor.consumed() as usize == non_dup + accepted as usize);
            accepted
        }
    }

    #[test]
    fn a_duplicate_of_a_mutable_slot_is_never_accepted_fast() {
        for dup_of in [0u8, 63, 64, 65, 127, 128, 200, 253] {
            assert!(!dup_fast_accepts(dup_of, &[dup_of as usize]));
        }
    }

    #[test]
    fn a_duplicate_of_a_read_only_slot_is_accepted_fast_whatever_other_slots_are_mutable() {
        for dup_of in [0u8, 63, 64, 65, 127, 128, 200, 253] {
            let other_mut: Vec<usize> = (0..=255).filter(|&s| s != dup_of as usize).collect();
            assert!(dup_fast_accepts(dup_of, &other_mut));
        }
    }
}

#[cfg(test)]
mod account_count_error_tests {
    use {super::account_count_error, crate::error::NaclacError};

    #[test]
    fn a_count_below_the_declared_accounts_is_not_enough_keys() {
        let none = account_count_error(0, 3);
        assert!(none == NaclacError::NotEnoughAccountKeys.err(0));
        let one_short = account_count_error(2, 3);
        assert!(one_short == NaclacError::NotEnoughAccountKeys.err(0));
    }

    #[test]
    fn any_other_rejected_count_is_too_many_entries() {
        let at_declared = account_count_error(3, 3);
        assert!(at_declared == NaclacError::TooManyAccountEntries.err(0));
        let above = account_count_error(200, 3);
        assert!(above == NaclacError::TooManyAccountEntries.err(0));
    }
}

#[cfg(test)]
mod lookup_slots_tests {
    use super::{default_lookup_slots, lookup_slots_with, max_lookup_slots, MAX_ACCOUNT_ENTRIES};

    #[test]
    fn the_default_is_the_smallest_tier_with_room_for_one_remaining_account() {
        for (declared, slots) in [
            (0, 64),
            (63, 64),
            (64, 128),
            (127, 128),
            (128, MAX_ACCOUNT_ENTRIES),
            (MAX_ACCOUNT_ENTRIES - 1, MAX_ACCOUNT_ENTRIES),
        ] {
            assert!(default_lookup_slots(declared) == slots);
        }
    }

    #[test]
    #[should_panic(expected = "has no room")]
    fn a_remaining_field_after_255_declared_accounts_has_no_room() {
        default_lookup_slots(MAX_ACCOUNT_ENTRIES);
    }

    #[test]
    fn explicit_slots_add_to_the_declared_accounts_without_overflowing() {
        assert!(lookup_slots_with(30, 10) == 40);
        assert!(lookup_slots_with(3, usize::MAX) == usize::MAX);
    }

    #[test]
    fn the_program_array_fits_the_largest_instruction() {
        assert!(max_lookup_slots(&[]) == 0);
        assert!(max_lookup_slots(&[3, 70, 5]) == 70);
    }
}

#[cfg(kani)]
mod kani_proofs {
    use super::*;

    /// A mask built with `mut_mask_set_bit` contains exactly that slot.
    #[kani::proof]
    fn prove_mask_contains_matches_mut_mask_set_bit() {
        let slot: u8 = kani::any();
        let mask = mut_mask_set_bit([0u64; 4], slot as usize);
        assert!(mask_contains(&mask, slot));
        let other: u8 = kani::any();
        kani::assume(other != slot);
        assert!(!mask_contains(&mask, other));
    }

    /// Proves `get`/`set`/`intersects` never panic for any `u8` index —
    /// `arr_index = index / 64` must stay `< 4` for the full `0..=255` range,
    /// which this exhaustively checks rather than assumes from the type
    /// shapes lining up.
    #[kani::proof]
    fn prove_account_bitvec_get_set_never_panics() {
        let mut bv = AccountBitvec::default();
        let index: u8 = kani::any();
        bv.set(index);
        let _ = bv.get(index);
        let mask: [u64; 4] = kani::any();
        let _ = bv.intersects(&mask);
    }

    /// Correctness, not just panic-freedom: setting a bit must make `get`
    /// report it set. A `set` that missed the real underlying bit (a wrong
    /// shift/index derivation) would silently defeat the whole
    /// duplicate-mutable-account guard while still "not panicking".
    #[kani::proof]
    fn prove_account_bitvec_set_then_get_is_true() {
        let mut bv = AccountBitvec::default();
        let index: u8 = kani::any();
        bv.set(index);
        assert!(bv.get(index), "set(index) must make get(index) true");
    }

    /// Correctness: setting one bit must not disturb any other bit — a
    /// guard whose `set` had any bit-index collision would let two
    /// different accounts alias the same tracked bit, silently defeating
    /// duplicate detection for one of them.
    #[kani::proof]
    fn prove_account_bitvec_set_does_not_disturb_other_bits() {
        let mut bv = AccountBitvec::default();
        let set_index: u8 = kani::any();
        let other_index: u8 = kani::any();
        kani::assume(set_index != other_index);
        let before = bv.get(other_index);
        bv.set(set_index);
        let after = bv.get(other_index);
        assert_eq!(
            before, after,
            "set(set_index) must not change get(other_index) for other_index != set_index"
        );
    }

    /// Correctness for `intersects`: a bitvec with exactly one bit set must
    /// report an intersection against a mask with that same bit set, and no
    /// intersection against a mask with only a different bit set.
    #[kani::proof]
    fn prove_account_bitvec_intersects_correctness() {
        let mut bv = AccountBitvec::default();
        let bit: u8 = kani::any();
        bv.set(bit);

        let mut same_mask = [0u64; 4];
        same_mask[(bit as usize) / 64] |= 1u64 << ((bit as usize) % 64);
        assert!(
            bv.intersects(&same_mask),
            "matching bit must be detected as intersecting"
        );

        let other_bit: u8 = kani::any();
        kani::assume(other_bit != bit);
        let mut other_mask = [0u64; 4];
        other_mask[(other_bit as usize) / 64] |= 1u64 << ((other_bit as usize) % 64);
        assert!(
            !bv.intersects(&other_mask),
            "non-matching bit must not be reported as intersecting"
        );
    }

    /// For every bitvec and mask, `first_intersection` does not panic and is
    /// `Some` exactly when `intersects` is `true`: the slot-reporting path must
    /// never accept a collision the boolean guard would have rejected, or the
    /// reverse.
    #[kani::proof]
    fn prove_account_bitvec_first_intersection_agrees_with_intersects() {
        let bv = AccountBitvec { data: kani::any() };
        let mask: [u64; 4] = kani::any();
        assert_eq!(bv.first_intersection(&mask).is_some(), bv.intersects(&mask));
    }

    /// A slot returned by `first_intersection` is set in both the bitvec and
    /// the mask, and no lower slot is set in both — it is the lowest shared
    /// slot, which is what the reported error index promises.
    #[kani::proof]
    fn prove_account_bitvec_first_intersection_is_lowest_shared_slot() {
        let bv = AccountBitvec { data: kani::any() };
        let mask: [u64; 4] = kani::any();
        let in_mask = |i: usize| (mask[i / 64] >> (i % 64)) & 1 == 1;
        if let Some(slot) = bv.first_intersection(&mask) {
            assert!(slot < 256);
            assert!(bv.get(slot as u8) && in_mask(slot));
            let lower: usize = kani::any();
            kani::assume(lower < slot);
            assert!(!(bv.get(lower as u8) && in_mask(lower)));
        }
    }

    /// `mut_mask_set_bit` is only ever called at macro-expansion time with a
    /// small literal `bit` (an account field's declaration index), never a
    /// user-controlled runtime value — its real contract is "safe for `bit
    /// < 256`", not "safe for all `usize`" (unlike `AccountBitvec::set`,
    /// whose `index: u8` bounds this at the type level, `bit` here is a bare
    /// `usize` with no such guarantee, and `mask[bit / 64]` panics
    /// out-of-bounds for `bit >= 256`). This proves the real contract
    /// exactly, plus the same set-bit/no-disturbance correctness
    /// `AccountBitvec::set` gets above — it does not claim totality over
    /// every `usize`, since that claim is false.
    #[kani::proof]
    fn prove_mut_mask_set_bit_within_contract() {
        let mask: [u64; 4] = kani::any();
        let bit: usize = kani::any();
        kani::assume(bit < 256);
        let result = mut_mask_set_bit(mask, bit);
        assert_eq!(
            (result[bit / 64] >> (bit % 64)) & 1,
            1,
            "the target bit must end up set"
        );
        for word in 0..4 {
            if word != bit / 64 {
                assert_eq!(
                    result[word], mask[word],
                    "words other than the target must be untouched"
                );
            }
        }
    }
}
