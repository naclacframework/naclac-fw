//! Unit tests for `src/cursor/account_cursor.rs`.

use {
    super::{AccountCursor, STATIC_ACCOUNT_DATA},
    crate::cursor::{account_header_check, mut_mask_set_bit, MAX_ACCOUNT_ENTRIES, NON_DUP_MARKER},
    alloc::{boxed::Box, vec, vec::Vec},
    core::mem::{size_of, MaybeUninit},
    pinocchio::account::AccountView,
};

const RECORD_WORDS: usize = (size_of::<u64>() + STATIC_ACCOUNT_DATA) / size_of::<u64>();
const _: () = assert!(RECORD_WORDS * size_of::<u64>() == size_of::<u64>() + STATIC_ACCOUNT_DATA);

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

/// Walks `dup_of + 1` read-only accounts, then runs the fast dup path against `mut_slots`.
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
