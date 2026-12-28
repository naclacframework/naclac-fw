//! Kani proofs for `src/cursor/account_cursor.rs`. Each one runs the cursor over records and a list
//! laid out as the runtime writes them, with every header, repeat and mask left open.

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
const RECORD_TAIL: usize = ROOM_TO_GROW + MAX_DATA + size_of::<u64>();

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

/// Two accounts without data as the runtime writes them, two repeats after them, and the list.
#[repr(C)]
struct Loaded {
    first: Empty,
    second: Empty,
    repeats: [u64; 2],
}

#[repr(C)]
struct Empty {
    account: RuntimeAccount,
    tail: MaybeUninit<[u8; ROOM_TO_GROW + size_of::<u64>()]>,
}

impl Empty {
    fn any() -> Self {
        Self {
            account: any_account(),
            tail: MaybeUninit::uninit(),
        }
    }
}

/// Which account each repeat names: 0 or 1.
#[derive(Clone, Copy)]
struct Repeats([u8; 2]);

impl Repeats {
    fn any() -> Self {
        let named: [u8; 2] = kani::any();
        kani::assume(named[0] < 2 && named[1] < 2);
        Self(named)
    }
}

impl Loaded {
    fn any(repeats: Repeats) -> Self {
        Self {
            first: Empty::any(),
            second: Empty::any(),
            repeats: [repeats.0[0] as u64, repeats.0[1] as u64],
        }
    }

    fn account(&self, slot: u8) -> &RuntimeAccount {
        if slot == 0 {
            &self.first.account
        } else {
            &self.second.account
        }
    }

    /// The runtime's list: both accounts, then the account each repeat names. Writes the repeats'
    /// own records too, so that the two always agree.
    fn list(&mut self, repeats: Repeats) -> [AccountView; 4] {
        self.repeats = [repeats.0[0] as u64, repeats.0[1] as u64];
        let start = self as *mut Loaded as *mut u8;
        let address = |slot: u8| {
            // SAFETY: both offsets are inside `self`, which outlives the list.
            unsafe {
                let record = start.add(slot as usize * size_of::<Empty>());
                AccountView::new_unchecked(record as *mut RuntimeAccount)
            }
        };
        [
            address(0),
            address(1),
            address(repeats.0[0]),
            address(repeats.0[1]),
        ]
    }
}

/// A cursor that has read both accounts and stands at the first repeat.
fn at_repeat(list: &[AccountView; 4]) -> AccountCursor {
    AccountCursor {
        accounts: list.as_ptr(),
        last: list[1].account_ptr() as *mut RuntimeAccount,
        consumed: 2,
        program_id: &PROGRAM_ID,
    }
}

/// Runs `take` at a first occurrence with any flags, address and data length. It must accept the
/// record exactly when `allowed` says so, then have kept the original length for the growth limit.
fn check_first_occurrence(
    allowed: impl Fn(Required, &RuntimeAccount) -> bool,
    take: impl FnOnce(&mut AccountCursor, u32, u32) -> bool,
) {
    let mut account = any_account();
    let data_len: u32 = kani::any();
    account.data_len = data_len as u64;
    let required = Required::any();
    let allowed = allowed(required, &account);

    let record: *mut RuntimeAccount = &mut account;
    // SAFETY: `account` outlives the view.
    let list = [unsafe { AccountView::new_unchecked(record) }];
    // SAFETY: the list has one entry, and nothing is borrowed.
    let mut cursor = unsafe { AccountCursor::new(list.as_ptr(), &PROGRAM_ID) };
    let (expected, mask) = required.header_check();
    let accepted = take(&mut cursor, expected, mask);

    kani::cover!(accepted, "a first occurrence can be accepted");
    kani::cover!(!accepted, "a first occurrence can be refused");
    assert!(accepted == allowed);
    if accepted {
        assert!(cursor.consumed == 1);
        assert!(cursor.last == record);
        // SAFETY: `record` points at `account`.
        assert!(unsafe { (*record).padding } == data_len.to_le_bytes());
    } else {
        assert!(cursor.consumed == 0);
        assert!(cursor.last.is_null());
    }
}

/// The fast path of a plain field takes a first occurrence exactly when it has the required flags.
#[kani::proof]
fn prove_a_plain_field_takes_a_first_occurrence_only_with_its_flags() {
    check_first_occurrence(Required::met_by, |cursor, expected, mask| {
        // SAFETY: the cursor stands at an entry of the list.
        unsafe { cursor.try_declared_fast(expected, mask) }
    });
}

/// The fast path of a `dup` field takes a first occurrence exactly when it has the required flags.
#[kani::proof]
fn prove_a_dup_field_takes_a_first_occurrence_only_with_its_flags() {
    check_first_occurrence(Required::met_by, |cursor, expected, mask| {
        // SAFETY: the cursor stands at an entry of the list.
        unsafe { cursor.try_declared_dup_fast(expected, mask) }
    });
}

/// The fast path of an optional field takes a first occurrence exactly when it has the required
/// flags or is the program id, which marks an absent account.
#[kani::proof]
#[kani::unwind(34)]
fn prove_an_optional_field_takes_a_first_occurrence_with_its_flags_or_the_program_id() {
    check_first_occurrence(
        |required, account| required.met_by(account) || is_program(account),
        |cursor, expected, mask| {
            // SAFETY: the cursor stands at an entry of the list.
            unsafe { cursor.try_declared_optional_fast(expected, mask) }
        },
    );
}

/// The slow path accepts a first occurrence exactly when it has the required flags, or is an
/// absent optional account, whatever the masks are.
#[kani::proof]
#[kani::unwind(34)]
fn prove_the_slow_path_takes_a_first_occurrence_only_with_its_flags() {
    let mut account = any_account();
    let required = Required::any();
    let optional: bool = kani::any();
    let allowed = required.met_by(&account) || (optional && is_program(&account));

    // SAFETY: `account` outlives the view.
    let list = [unsafe { AccountView::new_unchecked(&mut account) }];
    // SAFETY: the list has one entry, and nothing is borrowed.
    let cursor = unsafe { AccountCursor::new(list.as_ptr(), &PROGRAM_ID) };
    let (expected, mask) = required.header_check();
    let checks = [(expected, mask, optional)];
    // SAFETY: the list has one entry.
    let result = unsafe { cursor.finish_walk_slow(&checks, 1, &kani::any(), &kani::any()) };
    kani::cover!(result.is_ok(), "the slow path can accept a record");
    kani::cover!(result.is_err(), "the slow path can refuse a record");
    assert!(result.is_ok() == allowed);
}

/// The fast path of a `dup` field accepts a repeat exactly when the account has the required flags
/// and is not writable. A mutable slot only ever holds a writable account, so the repeat aliases
/// none.
#[kani::proof]
fn prove_a_repeat_never_aliases_a_writable_account_on_the_fast_path() {
    let repeats = Repeats::any();
    let mut loaded = Loaded::any(repeats);
    let list = loaded.list(repeats);
    let required = Required::any();
    let mut cursor = at_repeat(&list);
    let (expected, mask) = required.header_check();
    // SAFETY: the cursor stands at an entry of the list.
    let accepted = unsafe { cursor.try_declared_dup_fast(expected, mask) };

    let account = loaded.account(repeats.0[0]);
    kani::cover!(accepted, "a repeat can be accepted");
    kani::cover!(!accepted, "a repeat can be refused");
    assert!(accepted == (required.met_by(account) && account.is_writable == 0));
    assert!(cursor.consumed == 2 + accepted as u8);
    assert!(cursor.last == list[1].account_ptr() as *mut RuntimeAccount);
}

/// A field that is neither `dup` nor optional never accepts a repeat on the fast path.
#[kani::proof]
fn prove_a_plain_field_never_takes_a_repeat_on_the_fast_path() {
    let repeats = Repeats::any();
    let mut loaded = Loaded::any(repeats);
    let list = loaded.list(repeats);
    let mut cursor = at_repeat(&list);
    let (expected, mask) = Required::any().header_check();
    // SAFETY: the cursor stands at an entry of the list.
    assert!(!unsafe { cursor.try_declared_fast(expected, mask) });
    assert!(cursor.consumed == 2);
}

/// The fast path of an optional field accepts a repeat only of the program id, which marks an
/// absent account.
#[kani::proof]
#[kani::unwind(34)]
fn prove_an_optional_field_takes_only_a_repeat_of_the_program_id() {
    let repeats = Repeats::any();
    let mut loaded = Loaded::any(repeats);
    let list = loaded.list(repeats);
    let mut cursor = at_repeat(&list);
    let (expected, mask) = Required::any().header_check();
    // SAFETY: the cursor stands at an entry of the list.
    let accepted = unsafe { cursor.try_declared_optional_fast(expected, mask) };
    assert!(accepted == is_program(loaded.account(repeats.0[0])));
    assert!(cursor.consumed == 2 + accepted as u8);
}

/// Walks one repeat, the first or the second behind the accounts, and checks that the slow path
/// refuses it exactly when it touches a mutable slot or repeats into a unique one. A repeat of the
/// program id is an absent optional account and always passes.
fn check_forbidden_repeat(repeat: usize) {
    let repeats = Repeats::any();
    let mut loaded = Loaded::any(repeats);
    let list = loaded.list(repeats);
    let mut_mask: [u64; 4] = kani::any();
    let unique_mask: [u64; 4] = kani::any();
    let named = repeats.0[repeat];
    let slot = repeat + 2;
    let is_program = is_program(loaded.account(named));

    let mut cursor = at_repeat(&list);
    cursor.consumed = slot as u8;
    // SAFETY: the list has four entries, laid out behind `loaded`'s records.
    let result = unsafe { cursor.finish_walk_slow(&[], slot + 1, &mut_mask, &unique_mask) };
    kani::cover!(result.is_ok(), "a repeat can be accepted");
    kani::cover!(result.is_err(), "a repeat can be refused");
    let mutable = (mut_mask[0] >> slot | mut_mask[0] >> named) & 1 == 1;
    let unique = unique_mask[0] >> slot & 1 == 1;
    if is_program {
        assert!(result.is_ok(), "a repeat of the program id must pass");
    } else if mutable {
        assert!(result.is_err(), "a repeat of a mutable slot must fail");
    } else if unique {
        assert!(result.is_err(), "a repeat into a unique slot must fail");
    } else {
        assert!(result.is_ok(), "any other repeat must pass");
    }
}

/// See [`check_forbidden_repeat`], for the repeat right behind a full record.
#[kani::proof]
#[kani::unwind(34)]
fn prove_the_slow_path_rejects_a_forbidden_first_repeat() {
    check_forbidden_repeat(0);
}

/// See [`check_forbidden_repeat`], for a repeat behind another repeat.
#[kani::proof]
#[kani::unwind(34)]
fn prove_the_slow_path_rejects_a_forbidden_second_repeat() {
    check_forbidden_repeat(1);
}

/// The slow path's record keeping on its own, without any account memory: two repeats, each
/// recorded only when it counts, are refused exactly when a recorded one is forbidden.
#[kani::proof]
#[kani::unwind(6)]
fn prove_every_recorded_repeat_is_checked() {
    let mut_mask: [u64; 4] = kani::any();
    let unique_mask: [u64; 4] = kani::any();
    let mut duplicates: Option<DuplicateSlots> = None;
    let mut forbidden = false;
    for slot in 2..4u8 {
        let named: u8 = kani::any();
        kani::assume(named < 2);
        if kani::any() {
            DuplicateSlots::record_in(&mut duplicates, slot, named);
            let mutable = (mut_mask[0] >> slot | mut_mask[0] >> named) & 1 == 1;
            forbidden |= mutable || unique_mask[0] >> slot & 1 == 1;
        }
    }
    let refused = match &duplicates {
        Some(duplicates) => duplicates.check(&mut_mask, &unique_mask).is_err(),
        None => false,
    };
    assert!(refused == forbidden);
}

/// Recording a repeat keeps every slot recorded before it.
#[kani::proof]
#[kani::unwind(6)]
fn prove_a_second_record_keeps_the_first() {
    let named: [u8; 2] = kani::any();
    let mut duplicates = DuplicateSlots::default();
    duplicates.record(2, named[0]);
    duplicates.record(3, named[1]);
    let unique_mask: [u64; 4] = kani::any();
    let refused = duplicates.check(&[0; 4], &unique_mask).is_err();
    assert!(refused == (unique_mask[0] >> 2 & 0b11 != 0));
}

/// The slow path refuses two repeats in one walk exactly when one of them is forbidden.
#[kani::proof]
#[kani::unwind(34)]
fn prove_the_slow_path_checks_both_repeats_of_one_walk() {
    let repeats = Repeats::any();
    let mut loaded = Loaded::any(repeats);
    let list = loaded.list(repeats);
    let mut_mask: [u64; 4] = kani::any();
    let unique_mask: [u64; 4] = kani::any();
    let forbidden = |repeat: usize| {
        let named = repeats.0[repeat];
        let slot = repeat + 2;
        let mutable = (mut_mask[0] >> slot | mut_mask[0] >> named) & 1 == 1;
        let unique = unique_mask[0] >> slot & 1 == 1;
        !is_program(loaded.account(named)) && (mutable || unique)
    };
    let expected = forbidden(0) || forbidden(1);
    let last = list[1].account_ptr() as *mut RuntimeAccount;
    for repeat in 0..2 {
        // SAFETY: both repeats are laid out behind the second account.
        let marker = unsafe { AccountCursor::repeat_marker(last, 1, repeat + 2) };
        assert!(
            marker == repeats.0[repeat],
            "a repeat's record must be read back"
        );
    }

    // SAFETY: the list has four entries, laid out behind `loaded`'s records.
    let result = unsafe { at_repeat(&list).finish_walk_slow(&[], 4, &mut_mask, &unique_mask) };
    if expected {
        assert!(result.is_err(), "a forbidden repeat must fail");
    } else {
        assert!(result.is_ok(), "two allowed repeats must pass");
    }
}

/// The walked list equals the one the runtime writes, whichever account each repeat names.
#[cfg(feature = "account-walk")]
#[kani::proof]
#[kani::unwind(6)]
fn prove_the_walked_list_is_the_runtimes() {
    let repeats = Repeats::any();
    let mut loaded = Loaded::any(repeats);
    let expected = loaded.list(repeats);
    let mut walked = [MaybeUninit::<AccountView>::uninit(); 4];
    let records = &mut loaded as *mut Loaded as *mut u8;
    let list = walked.as_mut_ptr() as *mut AccountView;
    // SAFETY: `loaded` holds four records as the loader lays them out, and `walked` has room.
    assert!(unsafe { walk_records(records, 4, list) }.is_ok());
    for slot in 0..4 {
        // SAFETY: the walk wrote all four entries.
        let entry = unsafe { walked[slot].assume_init() };
        assert!(entry.account_ptr() == expected[slot].account_ptr());
    }
}

/// A repeat whose record names no earlier slot is an error at its own slot.
#[kani::proof]
#[kani::unwind(34)]
fn prove_the_slow_path_rejects_a_marker_that_names_no_earlier_slot() {
    let repeats = Repeats::any();
    let mut loaded = Loaded::any(repeats);
    let marker: u8 = kani::any();
    kani::assume(marker >= 2);
    let list = loaded.list(repeats);
    loaded.repeats[0] = marker as u64;
    let cursor = at_repeat(&list);
    // SAFETY: the list has at least three entries, laid out behind `loaded`'s records.
    let result = unsafe { cursor.finish_walk_slow(&[], 3, &kani::any(), &kani::any()) };
    assert!(result == Err(NaclacError::AccountBorrowFailed.err(2)));
}

/// The slow path accepts a declared account exactly when it has the required flags, or is an
/// absent optional account.
#[kani::proof]
#[kani::unwind(34)]
fn prove_the_slow_path_checks_every_required_flag() {
    let mut account = any_account();
    let required = Required::any();
    let optional: bool = kani::any();
    let slot: usize = kani::any();
    kani::assume(slot < MAX_ACCOUNT_ENTRIES);
    let allowed = required.met_by(&account) || (optional && is_program(&account));

    // SAFETY: `account` outlives the view.
    let list = [unsafe { AccountView::new_unchecked(&mut account) }];
    // SAFETY: the list has one entry, and nothing is borrowed.
    let cursor = unsafe { AccountCursor::new(list.as_ptr(), &PROGRAM_ID) };
    let (expected, mask) = required.header_check();
    let result = cursor.check_declared_flags(&list[0], slot, expected, mask, optional);
    assert!(result.is_ok() == allowed);
}

/// The record after an account starts at the first aligned address past its data, the room to
/// grow and the rent epoch.
#[kani::proof]
fn prove_the_next_record_is_the_next_aligned_address() {
    let mut record = Record {
        account: any_account(),
        tail: MaybeUninit::uninit(),
    };
    let data_len: usize = kani::any();
    kani::assume(data_len <= MAX_DATA);
    record.account.data_len = data_len as u64;
    let start = &mut record as *mut Record as *mut u8;
    // SAFETY: `record` has room for the data length it states.
    let next = unsafe { next_record(start as *mut RuntimeAccount) };
    let unpadded = size_of::<u64>() + STATIC_ACCOUNT_DATA + data_len;
    assert!(next == start.wrapping_add(unpadded.next_multiple_of(BPF_ALIGN_OF_U128)));
}

const INPUT_DATA: usize = 5;
const INPUT_UNPADDED: usize = ROOM_TO_GROW + INPUT_DATA + size_of::<u64>();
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
