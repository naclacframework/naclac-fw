//! Unit tests for `src/cursor/masks.rs`.

use super::{mask_contains, mut_mask_set_bit, AccountBitvec};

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

#[test]
fn reports_exactly_the_slots_set_in_the_mask() {
    for set in 0..=255usize {
        let mask = mut_mask_set_bit([0u64; 4], set);
        for slot in 0..=255u8 {
            assert!(mask_contains(&mask, slot) == (slot as usize == set));
        }
    }
}
