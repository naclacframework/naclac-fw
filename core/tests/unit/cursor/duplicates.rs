//! Unit tests for `src/cursor/duplicates.rs`.

use {
    super::DuplicateSlots,
    crate::{cursor::mut_mask_set_bit, error::NaclacError},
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

#[test]
fn a_later_repeat_does_not_hide_an_earlier_one() {
    let mut duplicates = None;
    DuplicateSlots::record_in(&mut duplicates, 2, 0);
    DuplicateSlots::record_in(&mut duplicates, 3, 0);
    let recorded = duplicates.unwrap();
    let every_slot_but_3 = [!0b1000, u64::MAX, u64::MAX, u64::MAX];
    let result = recorded.check(&[0; 4], &every_slot_but_3);
    assert!(result == Err(NaclacError::ConstraintDuplicateAccount.err(2)));
    let result = recorded.check(&[0; 4], &mask_of(&[3]));
    assert!(result == Err(NaclacError::ConstraintDuplicateAccount.err(3)));
}

/// Every pair of repeats over the first and last slots of each mask word.
#[test]
fn two_repeats_record_exactly_their_own_slots() {
    const SLOTS: [u8; 9] = [0, 1, 63, 64, 127, 128, 191, 192, 254];
    let pairs = || {
        SLOTS
            .into_iter()
            .flat_map(|later| SLOTS.into_iter().map(move |earlier| (later, earlier)))
    };
    for first in pairs() {
        for second in pairs() {
            let mut duplicates = None;
            DuplicateSlots::record_in(&mut duplicates, first.0, first.1);
            DuplicateSlots::record_in(&mut duplicates, second.0, second.1);
            let recorded = duplicates.unwrap();
            for slot in 0..=u8::MAX {
                let later = slot == first.0 || slot == second.0;
                let earlier = slot == first.1 || slot == second.1;
                assert!(recorded.repeats.get(slot) == later);
                assert!(recorded.involves(slot) == (later || earlier));
            }
        }
    }
}
