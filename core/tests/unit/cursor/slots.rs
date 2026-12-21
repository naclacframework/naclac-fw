//! Unit tests for `src/cursor/slots.rs`.

use {
    super::{
        account_count_error, default_lookup_slots, lookup_slots_with, max_lookup_slots,
        MAX_ACCOUNT_ENTRIES,
    },
    crate::error::NaclacError,
};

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
