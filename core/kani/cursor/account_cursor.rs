//! Kani proofs for `src/cursor/account_cursor.rs`. Each one runs the cursor over records laid out
//! as the loader writes them, with every header, marker and mask left open.

use {
    super::*,
    crate::{
        cursor::{account_header_check, MAX_ACCOUNT_ENTRIES},
        error::NaclacError,
        prelude::Address,
    },
    core::mem::MaybeUninit,
};

static PROGRAM_ID: Address = Address::new_from_array([7; 32]);

const MAX_DATA: usize = 16;

/// The bytes after an account's header: its data, the room to grow, and the rent epoch.
const RECORD_TAIL: usize = MAX_PERMITTED_DATA_INCREASE + MAX_DATA + size_of::<u64>();

#[repr(C)]
struct Record {
    account: RuntimeAccount,
    tail: MaybeUninit<[u8; RECORD_TAIL]>,
}

fn flag() -> u8 {
    kani::any::<bool>() as u8
}

/// An unborrowed account with any flags, whose address is the program id or another one.
fn any_account() -> RuntimeAccount {
    let address = if kani::any() { [7; 32] } else { [9; 32] };
    RuntimeAccount {
        borrow_state: NON_DUP_MARKER,
        is_signer: flag(),
        is_writable: flag(),
        executable: flag(),
        address: pinocchio::Address::new_from_array(address),
        ..Default::default()
    }
}

/// Any combination of required flags.
#[derive(Clone, Copy)]
struct Required {
    signer: bool,
    writable: bool,
    executable: bool,
}

impl Required {
    fn any() -> Self {
        Self {
            signer: kani::any(),
            writable: kani::any(),
            executable: kani::any(),
        }
    }

    fn header_check(self) -> (u32, u32) {
        account_header_check(self.signer, self.writable, self.executable)
    }

    fn met_by(self, account: &RuntimeAccount) -> bool {
        (!self.signer || account.is_signer == 1)
            && (!self.writable || account.is_writable == 1)
            && (!self.executable || account.executable == 1)
    }
}

fn is_program(account: &RuntimeAccount) -> bool {
    Address::from_address_ref(&account.address).0[0] == 7
}

/// A cursor that has read `consumed` accounts and stands at a duplicate record.
struct AtDuplicate {
    accounts: [RuntimeAccount; 2],
    record: u64,
    marker: u8,
    consumed: u8,
}

impl AtDuplicate {
    fn any() -> Self {
        let marker: u8 = kani::any();
        kani::assume(marker != NON_DUP_MARKER);
        let consumed: u8 = kani::any();
        kani::assume(consumed == 1 || consumed == 2);
        Self {
            accounts: [any_account(), any_account()],
            record: marker as u64,
            marker,
            consumed,
        }
    }

    fn lookup(&mut self) -> [AccountView; 3] {
        let first: *mut RuntimeAccount = self.accounts.as_mut_ptr();
        // SAFETY: both pointers are to accounts of this struct, which outlives the lookup.
        unsafe {
            [
                AccountView::new_unchecked(first),
                AccountView::new_unchecked(first.add(1)),
                AccountView::new_unchecked(first),
            ]
        }
    }

    fn cursor(&mut self, lookup: &mut [AccountView; 3]) -> AccountCursor {
        AccountCursor {
            ptr: &mut self.record as *mut u64 as *mut u8,
            lookup: lookup.as_mut_ptr(),
            consumed: self.consumed,
            duplicate: None,
            program_id: &PROGRAM_ID,
        }
    }

    /// The account the marker names, if the marker names one already read.
    fn original(&self) -> Option<&RuntimeAccount> {
        if self.marker < self.consumed {
            self.accounts.get(self.marker as usize)
        } else {
            None
        }
    }
}

/// Checks that the cursor moved past the duplicate record exactly when it `accepted` it, and that
/// the new slot then holds the account the marker names.
fn check_step(
    state: &AtDuplicate,
    cursor: &AccountCursor,
    lookup: &[AccountView; 3],
    accepted: bool,
) {
    let start = &state.record as *const u64 as *const u8;
    if accepted {
        assert!(cursor.consumed == state.consumed + 1);
        assert!(cursor.ptr as *const u8 == start.wrapping_add(size_of::<u64>()));
        let taken = lookup[state.consumed as usize].account_ptr();
        assert!(taken == lookup[state.marker as usize].account_ptr());
    } else {
        assert!(cursor.consumed == state.consumed);
        assert!(cursor.ptr as *const u8 == start);
    }
}

/// Runs `take` at a full record with any flags, address and data length. It must accept the record
/// exactly when `allowed` says so, then stand at the next aligned record and have kept the
/// original length for the growth limit.
fn check_full_record(
    allowed: impl Fn(Required, &RuntimeAccount) -> bool,
    take: impl FnOnce(&mut AccountCursor, u32, u32) -> bool,
) {
    let mut record = Record {
        account: any_account(),
        tail: MaybeUninit::uninit(),
    };
    let data_len: u32 = kani::any();
    kani::assume(data_len as usize <= MAX_DATA);
    record.account.data_len = data_len as u64;
    let required = Required::any();
    let allowed = allowed(required, &record.account);

    let mut lookup = [MaybeUninit::<AccountView>::uninit(); 1];
    let start = &mut record as *mut Record as *mut u8;
    let mut cursor = AccountCursor {
        ptr: start,
        lookup: lookup.as_mut_ptr() as *mut AccountView,
        consumed: 0,
        duplicate: None,
        program_id: &PROGRAM_ID,
    };
    let (expected, mask) = required.header_check();
    let accepted = take(&mut cursor, expected, mask);

    kani::cover!(accepted, "a full record can be accepted");
    kani::cover!(!accepted, "a full record can be refused");
    assert!(accepted == allowed);
    if accepted {
        assert!(cursor.consumed == 1);
        // SAFETY: the cursor wrote slot 0 when it took the record.
        let view = unsafe { lookup[0].assume_init() };
        assert!(view.account_ptr() as *const u8 == start as *const u8);
        let unpadded = size_of::<u64>() + STATIC_ACCOUNT_DATA + data_len as usize;
        assert!(cursor.ptr == start.wrapping_add(unpadded.next_multiple_of(BPF_ALIGN_OF_U128)));
        assert!(record.account.padding == data_len.to_le_bytes());
    } else {
        assert!(cursor.consumed == 0);
        assert!(cursor.ptr == start);
    }
}

/// The fast path of a plain field takes a full record exactly when it has the required flags.
#[kani::proof]
fn prove_a_plain_field_takes_a_record_only_with_its_flags() {
    check_full_record(Required::met_by, |cursor, expected, mask| {
        // SAFETY: the cursor stands at a complete record, and the lookup has a slot for it.
        unsafe { cursor.try_declared_fast(expected, mask) }
    });
}

/// The fast path of a `dup` field takes a full record exactly when it has the required flags.
#[kani::proof]
fn prove_a_dup_field_takes_a_record_only_with_its_flags() {
    let mut_mask: [u64; 4] = kani::any();
    check_full_record(Required::met_by, |cursor, expected, mask| {
        // SAFETY: the cursor stands at a complete record, and the lookup has a slot for it.
        unsafe { cursor.try_declared_dup_fast(expected, mask, &mut_mask) }
    });
}

/// The fast path of an optional field takes a full record exactly when it has the required flags
/// or is the program id, which marks an absent account.
#[kani::proof]
#[kani::unwind(34)]
fn prove_an_optional_field_takes_a_record_with_its_flags_or_the_program_id() {
    check_full_record(
        |required, account| required.met_by(account) || is_program(account),
        |cursor, expected, mask| {
            // SAFETY: the cursor stands at a complete record, and the lookup has a slot for it.
            unsafe { cursor.try_declared_optional_fast(expected, mask) }
        },
    );
}

/// The slow path accepts a full record exactly when it has the required flags, or is an absent
/// optional account, whatever the masks are.
#[kani::proof]
#[kani::unwind(34)]
fn prove_the_slow_path_takes_a_record_only_with_its_flags() {
    let mut record = Record {
        account: any_account(),
        tail: MaybeUninit::uninit(),
    };
    let required = Required::any();
    let optional: bool = kani::any();
    let account = &record.account;
    let allowed = required.met_by(account) || (optional && is_program(account));

    let mut lookup = [MaybeUninit::<AccountView>::uninit(); 1];
    let cursor = AccountCursor {
        ptr: &mut record as *mut Record as *mut u8,
        lookup: lookup.as_mut_ptr() as *mut AccountView,
        consumed: 0,
        duplicate: None,
        program_id: &PROGRAM_ID,
    };
    let (expected, mask) = required.header_check();
    let checks = [(expected, mask, optional)];
    // SAFETY: one record is left, and the lookup has a slot for it.
    let result = unsafe { cursor.finish_walk_slow(&checks, 1, &kani::any(), &kani::any()) };
    kani::cover!(result.is_ok(), "the slow path can accept a record");
    kani::cover!(result.is_err(), "the slow path can refuse a record");
    assert!(result.is_ok() == allowed);
}

/// The fast path of a `dup` field accepts a duplicate exactly when it names an account already
/// read, in a slot that is not mutable, with the required flags.
#[kani::proof]
fn prove_a_duplicate_never_aliases_a_mutable_slot_on_the_fast_path() {
    let mut state = AtDuplicate::any();
    let mut lookup = state.lookup();
    let required = Required::any();
    let mut_mask: [u64; 4] = kani::any();
    let original = state.original();
    let allowed = original.is_some_and(|account| required.met_by(account))
        && !mask_contains(&mut_mask, state.marker);

    let mut cursor = state.cursor(&mut lookup);
    let (expected, mask) = required.header_check();
    // SAFETY: the cursor stands at a duplicate record, and the lookup has a slot for it.
    let accepted = unsafe { cursor.try_declared_dup_fast(expected, mask, &mut_mask) };

    kani::cover!(accepted, "a duplicate can be accepted");
    kani::cover!(!accepted, "a duplicate can be refused");
    assert!(accepted == allowed);
    check_step(&state, &cursor, &lookup, accepted);
}

/// A field that is neither `dup` nor optional never accepts a duplicate on the fast path.
#[kani::proof]
fn prove_a_plain_field_never_takes_a_duplicate_on_the_fast_path() {
    let mut state = AtDuplicate::any();
    let mut lookup = state.lookup();
    let mut cursor = state.cursor(&mut lookup);
    let (expected, mask) = Required::any().header_check();
    // SAFETY: the cursor stands at a duplicate record, and the lookup has a slot for it.
    let accepted = unsafe { cursor.try_declared_fast(expected, mask) };

    assert!(!accepted);
    check_step(&state, &cursor, &lookup, false);
}

/// The fast path of an optional field accepts a duplicate only of the program id, which marks an
/// absent account.
#[kani::proof]
#[kani::unwind(34)]
fn prove_an_optional_field_takes_only_a_duplicate_of_the_program_id() {
    let mut state = AtDuplicate::any();
    let mut lookup = state.lookup();
    let allowed = state.original().is_some_and(is_program);

    let mut cursor = state.cursor(&mut lookup);
    let (expected, mask) = Required::any().header_check();
    // SAFETY: the cursor stands at a duplicate record, and the lookup has a slot for it.
    let accepted = unsafe { cursor.try_declared_optional_fast(expected, mask) };

    assert!(accepted == allowed);
    check_step(&state, &cursor, &lookup, accepted);
}

/// The slow path rejects a marker that names no account already read, and a duplicate that touches
/// a mutable slot or repeats into a unique one. A duplicate of the program id is an absent
/// optional account and always passes.
#[kani::proof]
#[kani::unwind(34)]
fn prove_the_slow_path_rejects_every_forbidden_duplicate() {
    let mut state = AtDuplicate::any();
    let mut lookup = state.lookup();
    let mut_mask: [u64; 4] = kani::any();
    let unique_mask: [u64; 4] = kani::any();
    let slot = state.consumed;
    let mutable = mask_contains(&mut_mask, slot) || mask_contains(&mut_mask, state.marker);
    let (named, absent) = match state.original() {
        Some(original) => (true, is_program(original)),
        None => (false, false),
    };

    let count = slot as usize + 1;
    let cursor = state.cursor(&mut lookup);
    // SAFETY: one record is left, it is a duplicate, and the lookup has a slot for it.
    let result = unsafe { cursor.finish_walk_slow(&[], count, &mut_mask, &unique_mask) };

    if !named {
        assert!(result == Err(NaclacError::AccountBorrowFailed.err(slot as usize)));
    } else if absent {
        assert!(result.is_ok());
    } else {
        assert!(result.is_err() == (mutable || mask_contains(&unique_mask, slot)));
    }
}

/// The slow path accepts a declared account exactly when it has the required flags, or is an
/// absent optional account.
#[kani::proof]
#[kani::unwind(34)]
fn prove_the_slow_path_checks_every_required_flag() {
    let mut state = AtDuplicate::any();
    let mut lookup = state.lookup();
    let required = Required::any();
    let optional: bool = kani::any();
    let slot: usize = kani::any();
    kani::assume(slot < MAX_ACCOUNT_ENTRIES);
    let account = &state.accounts[0];
    let allowed = required.met_by(account) || (optional && is_program(account));

    let view = lookup[0];
    let cursor = state.cursor(&mut lookup);
    let (expected, mask) = required.header_check();
    let result = cursor.check_declared_flags(&view, slot, expected, mask, optional);
    assert!(result.is_ok() == allowed);
}

const INPUT_DATA: usize = 5;
const INPUT_UNPADDED: usize = MAX_PERMITTED_DATA_INCREASE + INPUT_DATA + size_of::<u64>();
const INPUT_TAIL: usize = INPUT_UNPADDED.next_multiple_of(BPF_ALIGN_OF_U128);

/// One full record of `INPUT_DATA` bytes of data, a duplicate of it, and the instruction after them.
#[repr(C)]
struct Input {
    num_accounts: u64,
    account: RuntimeAccount,
    tail: MaybeUninit<[u8; INPUT_TAIL]>,
    duplicate: u64,
    ix_data_len: u64,
    ix_data: [u8; 4],
    program_id: [u8; 32],
}

/// `parse_ix_context` finds the instruction data and the program id behind a full record and a
/// duplicate one, whatever the account's flags are.
#[kani::proof]
#[kani::unwind(3)]
fn prove_the_instruction_is_found_behind_the_accounts() {
    let mut account = any_account();
    account.data_len = INPUT_DATA as u64;
    let mut input = Input {
        num_accounts: 2,
        account,
        tail: MaybeUninit::uninit(),
        duplicate: 0,
        ix_data_len: 4,
        ix_data: kani::any(),
        program_id: [7; 32],
    };
    let start = &mut input as *mut Input as *mut u8;
    // SAFETY: `input` is laid out as the loader's buffer for two accounts, and none is borrowed.
    let (program_id, ix_data) = unsafe { parse_ix_context(start, 2) };
    assert!(ix_data.len() == 4);
    assert!(ix_data.as_ptr() == input.ix_data.as_ptr());
    assert!(program_id as *const pinocchio::Address as *const u8 == input.program_id.as_ptr());
}
