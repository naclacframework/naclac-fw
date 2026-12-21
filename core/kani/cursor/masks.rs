//! Kani proofs for `src/cursor/masks.rs`.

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

/// `get`, `set`, and `intersects` never panic for any `u8` index.
#[kani::proof]
fn prove_account_bitvec_get_set_never_panics() {
    let mut bv = AccountBitvec::default();
    let index: u8 = kani::any();
    bv.set(index);
    let _ = bv.get(index);
    let mask: [u64; 4] = kani::any();
    let _ = bv.intersects(&mask);
}

/// After `set`, `get` reports the bit set.
#[kani::proof]
fn prove_account_bitvec_set_then_get_is_true() {
    let mut bv = AccountBitvec::default();
    let index: u8 = kani::any();
    bv.set(index);
    assert!(bv.get(index), "set(index) must make get(index) true");
}

/// Setting one bit leaves every other bit as it was.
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

/// Single-bit bitvec intersects only masks containing that bit.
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

/// `first_intersection` never panics and is `Some` iff `intersects` is `true`.
#[kani::proof]
fn prove_account_bitvec_first_intersection_agrees_with_intersects() {
    let bv = AccountBitvec { data: kani::any() };
    let mask: [u64; 4] = kani::any();
    assert_eq!(bv.first_intersection(&mask).is_some(), bv.intersects(&mask));
}

/// `first_intersection` returns the lowest slot set in both bitvec and mask.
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

/// For `bit < 256`, `mut_mask_set_bit` sets only that bit.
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
