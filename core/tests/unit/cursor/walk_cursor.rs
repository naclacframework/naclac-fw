//! Unit tests for `src/cursor/walk_cursor.rs`.

use {
    super::{AccountCursor, AccountsRef},
    crate::{
        cursor::{
            account_header_check, mut_mask_set_bit, records::STATIC_ACCOUNT_DATA, NON_DUP_MARKER,
        },
        error::NaclacError,
        prelude::{Address, ProgramError},
    },
    alloc::{boxed::Box, vec, vec::Vec},
    core::mem::size_of,
    pinocchio::account::AccountView,
};

const RECORD_WORDS: usize = (size_of::<u64>() + STATIC_ACCOUNT_DATA) / size_of::<u64>();
const _: () = assert!(RECORD_WORDS * size_of::<u64>() == size_of::<u64>() + STATIC_ACCOUNT_DATA);

const NO_FLAGS: (u32, u32) = account_header_check(false, false, false);
const WRITABLE: (u32, u32) = account_header_check(false, true, false);

/// A program id that no account of these tests has, and one that all of them have.
const OTHER: u8 = 7;
const EVERY: u8 = 0;

#[derive(Clone, Copy)]
enum Slot {
    ReadOnly,
    Writable,
    /// A repeat of the account in an earlier slot.
    Repeat(u8),
}
use Slot::{ReadOnly, Repeat, Writable};

/// The loader's records for `slots`, every account at the zero address with no data, and room for
/// their views.
struct Input {
    records: Vec<u64>,
    views: Vec<core::mem::MaybeUninit<AccountView>>,
}

impl Input {
    fn cursor(&mut self, program: u8) -> AccountCursor {
        let program_id: &'static Address =
            Box::leak(Box::new(Address::new_from_array([program; 32])));
        let accounts = AccountsRef {
            records: self.records.as_mut_ptr() as *mut u8,
            views: self.views.as_mut_ptr() as *mut AccountView,
        };
        // SAFETY: the records are laid out as the loader writes them, one per slot.
        unsafe { AccountCursor::new(accounts, program_id) }
    }
}

fn input(slots: &[Slot]) -> Input {
    let mut records = Vec::new();
    for slot in slots {
        match *slot {
            Repeat(earlier) => records.push(earlier as u64),
            ReadOnly | Writable => {
                let writable = matches!(slot, Writable) as u64;
                let start = records.len();
                records.resize(start + RECORD_WORDS, 0);
                records[start] = NON_DUP_MARKER as u64 | writable << 16;
            }
        }
    }
    Input {
        records,
        views: vec![core::mem::MaybeUninit::uninit(); slots.len()],
    }
}

/// Takes `count` accounts on the plain fast path, then asks `path` for the one after them.
fn after(
    slots: &[Slot],
    program: u8,
    count: usize,
    path: unsafe fn(&mut AccountCursor, u32, u32) -> bool,
    (expected, mask): (u32, u32),
) -> bool {
    let mut input = input(slots);
    let mut cursor = input.cursor(program);
    // SAFETY: `slots` has more than `count` accounts.
    unsafe {
        for _ in 0..count {
            assert!(cursor.try_declared_fast(NO_FLAGS.0, NO_FLAGS.1));
        }
        path(&mut cursor, expected, mask)
    }
}

fn repeat_behind(count: usize, first: Slot) -> Vec<Slot> {
    let mut slots = vec![first; count];
    slots.push(Repeat(count as u8 - 1));
    slots
}

#[test]
fn a_dup_field_takes_a_repeat_only_of_an_account_that_is_not_writable() {
    for count in [1usize, 2, 64, 65, 200] {
        let read_only = repeat_behind(count, ReadOnly);
        let writable = repeat_behind(count, Writable);
        let path = AccountCursor::try_declared_dup_fast;
        assert!(after(&read_only, OTHER, count, path, NO_FLAGS));
        assert!(!after(&writable, OTHER, count, path, NO_FLAGS));
        assert!(!after(&writable, OTHER, count, path, WRITABLE));
    }
}

#[test]
fn a_plain_field_never_takes_a_repeat() {
    let slots = [ReadOnly, Repeat(0)];
    let path = AccountCursor::try_declared_fast;
    assert!(!after(&slots, OTHER, 1, path, NO_FLAGS));
}

#[test]
fn an_optional_field_takes_a_repeat_only_of_the_program_id() {
    let slots = [ReadOnly, Repeat(0)];
    let path = AccountCursor::try_declared_optional_fast;
    assert!(after(&slots, EVERY, 1, path, WRITABLE));
    assert!(!after(&slots, OTHER, 1, path, WRITABLE));
}

fn mask(slots: &[usize]) -> [u64; 4] {
    slots
        .iter()
        .fold([0u64; 4], |mask, &slot| mut_mask_set_bit(mask, slot))
}

fn walk(
    slots: &[Slot],
    program: u8,
    mutable: &[usize],
    unique: &[usize],
) -> Result<(), ProgramError> {
    let mut input = input(slots);
    let cursor = input.cursor(program);
    // SAFETY: the records and views cover every slot.
    unsafe { cursor.finish_walk_slow(&[], slots.len(), &mask(mutable), &mask(unique)) }
}

/// Two accounts, then two repeats naming either of them, against every choice of one mutable and
/// one unique slot.
#[test]
fn every_repeat_of_two_accounts_is_judged_the_same_way() {
    for a in 0..2u8 {
        for b in 0..2u8 {
            let slots = [Writable, Writable, Repeat(a), Repeat(b)];
            for mutable in 0..4 {
                for unique in 0..4 {
                    let involved = [a as usize, b as usize, 2, 3];
                    let expected = if involved.contains(&mutable) {
                        Err(NaclacError::ConstraintDuplicateMutableAccount.err(mutable))
                    } else if unique >= 2 {
                        Err(NaclacError::ConstraintDuplicateAccount.err(unique))
                    } else {
                        Ok(())
                    };
                    assert!(walk(&slots, OTHER, &[mutable], &[unique]) == expected);
                    assert!(walk(&slots, EVERY, &[mutable], &[unique]).is_ok());
                }
            }
        }
    }
}

#[test]
fn a_marker_that_names_no_earlier_account_is_refused() {
    let result = walk(&[ReadOnly, Repeat(1)], OTHER, &[], &[]);
    assert!(result == Err(NaclacError::AccountBorrowFailed.err(1)));
}

#[test]
fn every_view_points_at_its_record() {
    let mut input = input(&[ReadOnly, Writable, Repeat(0), ReadOnly]);
    let start = input.records.as_mut_ptr();
    let cursor = input.cursor(OTHER);
    // SAFETY: the records and views cover every slot.
    assert!(unsafe { cursor.finish_walk_slow(&[], 4, &[0; 4], &[0; 4]) }.is_ok());
    let words = [0, RECORD_WORDS, 0, 2 * RECORD_WORDS + 1];
    for (view, word) in input.views.iter().zip(words) {
        // SAFETY: the walk wrote every view, and `word` is inside the records.
        let (view, record) = unsafe { (view.assume_init(), start.add(word)) };
        assert!(view.account_ptr() as *const u64 == record as *const u64);
    }
}
