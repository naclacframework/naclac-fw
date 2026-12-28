//! Unit tests for `src/cursor/account_cursor.rs`.

use {
    super::{account_list, AccountCursor, STATIC_ACCOUNT_DATA},
    crate::{
        cursor::{account_header_check, mut_mask_set_bit, NON_DUP_MARKER},
        error::NaclacError,
        prelude::{Address, ProgramError},
    },
    alloc::{boxed::Box, vec, vec::Vec},
    core::mem::size_of,
    pinocchio::account::{AccountView, RuntimeAccount},
};

#[cfg(feature = "account-walk")]
use super::{walk_records, AccountList};

const RECORD_WORDS: usize = (size_of::<u64>() + STATIC_ACCOUNT_DATA) / size_of::<u64>();
const _: () = assert!(RECORD_WORDS * size_of::<u64>() == size_of::<u64>() + STATIC_ACCOUNT_DATA);

const NO_FLAGS: (u32, u32) = account_header_check(false, false, false);
const WRITABLE: (u32, u32) = account_header_check(false, true, false);

#[derive(Clone, Copy)]
enum Slot {
    ReadOnly,
    Writable,
    /// A repeat of the account in an earlier slot.
    Repeat(u8),
}
use Slot::{ReadOnly, Repeat, Writable};

/// The runtime's records for `slots`, every account at the zero address with no data, and the
/// list of their addresses.
struct Input {
    _records: Vec<u64>,
    list: Vec<AccountView>,
}

fn input(slots: &[Slot]) -> Input {
    let mut records = vec![0u64; slots.len() * RECORD_WORDS];
    let start = records.as_mut_ptr();
    let mut list: Vec<AccountView> = Vec::new();
    let mut word = 0;
    for slot in slots {
        // SAFETY: `word` stays inside `records`, which `Input` keeps alive.
        let record = unsafe { start.add(word) };
        let first = |header: u64| unsafe {
            *record = header;
            AccountView::new_unchecked(record as *mut RuntimeAccount)
        };
        let (view, words) = match *slot {
            ReadOnly => (first(NON_DUP_MARKER as u64), RECORD_WORDS),
            Writable => (first(NON_DUP_MARKER as u64 | 1 << 16), RECORD_WORDS),
            Repeat(earlier) => {
                unsafe { *record = earlier as u64 };
                (list[earlier as usize], 1)
            }
        };
        list.push(view);
        word += words;
    }
    Input {
        _records: records,
        list,
    }
}

impl Input {
    /// A cursor for a program at `[program; 32]`.
    fn cursor(&self, program: u8) -> AccountCursor {
        let program_id: &'static Address =
            Box::leak(Box::new(Address::new_from_array([program; 32])));
        unsafe { AccountCursor::new(self.list.as_ptr(), program_id) }
    }

    fn walk_slow(
        &self,
        cursor: AccountCursor,
        mut_slots: &[usize],
        unique_slots: &[usize],
    ) -> Result<(), ProgramError> {
        let mask = |slots: &[usize]| {
            slots
                .iter()
                .fold([0u64; 4], |mask, &slot| mut_mask_set_bit(mask, slot))
        };
        unsafe {
            cursor.finish_walk_slow(&[], self.list.len(), &mask(mut_slots), &mask(unique_slots))
        }
    }
}

fn accounts_then_repeat(kind: Slot, repeat_of: u8) -> Vec<Slot> {
    let mut slots = vec![kind; repeat_of as usize + 1];
    slots.push(Repeat(repeat_of));
    slots
}

/// Whether each fast path (plain, `dup`, optional) accepts the last account of `slots`.
fn fast_paths_accept(slots: &[Slot], program: u8) -> [bool; 3] {
    let input = input(slots);
    let (expected, mask) = NO_FLAGS;
    let paths: [unsafe fn(&mut AccountCursor, u32, u32) -> bool; 3] = [
        AccountCursor::try_declared_fast,
        AccountCursor::try_declared_dup_fast,
        AccountCursor::try_declared_optional_fast,
    ];
    paths.map(|path| {
        let mut cursor = input.cursor(program);
        for _ in 1..slots.len() {
            assert!(unsafe { cursor.try_declared_dup_fast(expected, mask) });
        }
        let accepted = unsafe { path(&mut cursor, expected, mask) };
        assert!(cursor.consumed as usize == slots.len() - 1 + accepted as usize);
        accepted
    })
}

const DISTANCES: [u8; 8] = [0, 1, 63, 64, 65, 127, 128, 253];

#[test]
fn no_fast_path_accepts_a_repeat_of_a_writable_account() {
    for repeat_of in DISTANCES {
        let slots = accounts_then_repeat(Writable, repeat_of);
        assert!(fast_paths_accept(&slots, 7) == [false; 3]);
    }
}

#[test]
fn only_a_dup_field_accepts_a_repeat_of_a_read_only_account() {
    for repeat_of in DISTANCES {
        let slots = accounts_then_repeat(ReadOnly, repeat_of);
        assert!(fast_paths_accept(&slots, 7) == [false, true, false]);
    }
}

#[test]
fn a_plain_field_rejects_a_repeat_right_after_an_accepted_repeat() {
    let slots = [ReadOnly, ReadOnly, Repeat(1), Repeat(0)];
    assert!(fast_paths_accept(&slots, 7) == [false, true, false]);
}

#[test]
fn an_optional_field_accepts_a_repeat_of_the_program_id() {
    let slots = accounts_then_repeat(Writable, 0);
    assert!(fast_paths_accept(&slots, 0) == [false, false, true]);
}

#[test]
fn a_new_account_is_accepted_after_repeats() {
    let slots = [ReadOnly, Repeat(0), Repeat(0), ReadOnly];
    assert!(fast_paths_accept(&slots, 7) == [true; 3]);
}

#[test]
fn a_first_occurrence_needs_the_declared_flags() {
    let (expected, mask) = WRITABLE;
    for (slot, accepted) in [(ReadOnly, false), (Writable, true)] {
        let input = input(&[slot]);
        assert!(unsafe { input.cursor(7).try_declared_fast(expected, mask) } == accepted);
        assert!(unsafe { input.cursor(7).try_declared_dup_fast(expected, mask) } == accepted);
        assert!(unsafe { input.cursor(7).try_declared_optional_fast(expected, mask) } == accepted);
    }
}

#[test]
fn a_trailing_repeat_of_a_mutable_slot_is_reported_at_the_declared_slot() {
    let input = input(&[ReadOnly, Repeat(0)]);
    let result = input.walk_slow(input.cursor(7), &[0], &[0]);
    assert!(result == Err(NaclacError::ConstraintDuplicateMutableAccount.err(0)));
}

#[test]
fn a_trailing_repeat_of_the_program_id_is_not_reported() {
    let input = input(&[ReadOnly, Repeat(0)]);
    assert!(input.walk_slow(input.cursor(0), &[0], &[0]).is_ok());
}

/// Two runs of repeats, so a repeat's record is found at every distance from a full one.
const MIXED: [Slot; 8] = [
    ReadOnly,
    ReadOnly,
    Repeat(0),
    Repeat(1),
    ReadOnly,
    Repeat(4),
    Repeat(1),
    ReadOnly,
];

#[test]
fn the_slow_path_names_both_slots_of_every_repeat() {
    let input = input(&MIXED);
    let walk =
        |mutable: &[usize], unique: &[usize]| input.walk_slow(input.cursor(7), mutable, unique);
    for (slot, kind) in MIXED.iter().enumerate() {
        let mutable = walk(&[slot], &[]);
        let unique = walk(&[], &[slot]);
        let is_repeat = matches!(kind, Repeat(_));
        let repeats_it = |other: &Slot| matches!(other, Repeat(s) if *s as usize == slot);
        let involved = is_repeat || MIXED.iter().any(repeats_it);
        assert!(mutable.is_err() == involved);
        assert!(unique.is_err() == is_repeat);
        if involved {
            assert!(mutable == Err(NaclacError::ConstraintDuplicateMutableAccount.err(slot)));
        }
        if is_repeat {
            assert!(unique == Err(NaclacError::ConstraintDuplicateAccount.err(slot)));
        }
    }
}

/// Every pair of repeats of two accounts, with either, both or neither being the program id, under
/// every mask of the four slots: a repeat is refused exactly when it is not of the program id and
/// touches a mutable slot or repeats into a unique one.
#[test]
fn the_slow_path_refuses_exactly_the_forbidden_repeats() {
    let program_id: &'static Address = Box::leak(Box::new(Address::new_from_array([7; 32])));
    let (expected, mask) = NO_FLAGS;
    for case in 0..16u8 {
        let named = [case & 1, case >> 1 & 1];
        let is_program = [case >> 2 & 1 == 1, case >> 3 & 1 == 1];
        let input = input(&[ReadOnly, ReadOnly, Repeat(named[0]), Repeat(named[1])]);
        for (view, program) in input.list.iter().zip(is_program) {
            let address = if program { [7; 32] } else { [9; 32] };
            let record = view.account_ptr() as *mut RuntimeAccount;
            unsafe { (*record).address = pinocchio::Address::new_from_array(address) };
        }
        for masks in 0..=u8::MAX {
            let (mutable, unique) = (masks & 0xF, masks >> 4);
            let forbidden = (0..2).any(|repeat| {
                let earlier = named[repeat];
                let slot = repeat as u8 + 2;
                let touches_mutable = (mutable >> slot | mutable >> earlier) & 1 == 1;
                !is_program[earlier as usize] && (touches_mutable || unique >> slot & 1 == 1)
            });
            for taken in 0..=2 {
                let mut cursor = unsafe { AccountCursor::new(input.list.as_ptr(), program_id) };
                for _ in 0..taken {
                    assert!(unsafe { cursor.try_declared_fast(expected, mask) });
                }
                let (mutable, unique) = ([mutable as u64, 0, 0, 0], [unique as u64, 0, 0, 0]);
                let result = unsafe { cursor.finish_walk_slow(&[], 4, &mutable, &unique) };
                assert!(result.is_err() == forbidden);
            }
        }
    }
}

#[test]
fn the_slow_path_continues_from_any_slot_the_fast_path_stopped_at() {
    let input = input(&MIXED);
    let (expected, mask) = NO_FLAGS;
    for taken in 0..=6 {
        let mut cursor = input.cursor(7);
        for _ in 0..taken {
            assert!(unsafe { cursor.try_declared_dup_fast(expected, mask) });
        }
        let result = input.walk_slow(cursor, &[1], &[]);
        assert!(result == Err(NaclacError::ConstraintDuplicateMutableAccount.err(1)));
    }
}

#[test]
fn a_marker_that_names_no_earlier_slot_is_an_error() {
    let mut input = input(&[ReadOnly, ReadOnly]);
    input.list[1] = input.list[0];
    let result = input.walk_slow(input.cursor(7), &[], &[]);
    assert!(result == Err(NaclacError::AccountBorrowFailed.err(1)));
}

#[cfg(feature = "account-walk")]
#[test]
fn the_walked_list_is_the_one_the_runtime_would_pass() {
    let mut input = input(&MIXED);
    let mut walked = [core::mem::MaybeUninit::<AccountView>::uninit(); MIXED.len()];
    let records = input._records.as_mut_ptr() as *mut u8;
    let list = walked.as_mut_ptr() as *mut AccountView;
    // SAFETY: `records` holds a record for each slot, and `walked` has room for them.
    assert!(unsafe { walk_records(records, MIXED.len(), list) }.is_ok());
    for (walked, listed) in walked.iter().zip(&input.list) {
        assert!(unsafe { walked.assume_init() }.account_ptr() == listed.account_ptr());
    }
}

#[cfg(feature = "account-walk")]
#[test]
fn walking_refuses_a_marker_that_names_no_earlier_account() {
    let mut input = input(&[ReadOnly, Repeat(0)]);
    input._records[RECORD_WORDS] = 1;
    let mut walked = [core::mem::MaybeUninit::<AccountView>::uninit(); 2];
    let records = input._records.as_mut_ptr() as *mut u8;
    let list = walked.as_mut_ptr() as *mut AccountView;
    // SAFETY: `records` holds both records, and `walked` has room for them.
    let result = unsafe { walk_records(records, 2, list) };
    assert!(result == Err(NaclacError::AccountBorrowFailed.err(1)));
}

#[cfg(feature = "account-walk")]
#[test]
fn a_walked_list_stops_at_its_slot_count() {
    let input = input(&[ReadOnly, ReadOnly]);
    let mut buffer = vec![2u64];
    buffer.extend_from_slice(&input._records);
    let start = buffer.as_mut_ptr() as *mut u8;
    let mut list = AccountList::<1>::empty();
    // SAFETY: `buffer` is the loader's account count followed by that many records.
    let entries = unsafe { list.get(start, 2, core::ptr::null()) };
    let entries = entries.ok().unwrap();
    // SAFETY: the list holds one entry.
    let first = unsafe { *entries };
    assert!(first.account_ptr() as *const u8 == unsafe { start.add(size_of::<u64>()) });
}

#[test]
fn the_list_is_at_the_first_aligned_address_after_the_program_id() {
    let buffer = [0u64; 8];
    let start = buffer.as_ptr() as *const u8;
    for offset in 0..=16usize {
        let list = unsafe { account_list(start.add(offset)) };
        let expected = (offset + 32).next_multiple_of(8);
        assert!(list as *const u8 == unsafe { start.add(expected) });
    }
}
