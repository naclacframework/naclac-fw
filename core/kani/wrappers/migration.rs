//! Kani proofs for `src/wrappers/accounts/migration.rs`.

use super::distinguishable;

/// Two discriminators are accepted only when no account data starts with both of them.
#[kani::proof]
#[kani::unwind(10)]
fn prove_accepted_discriminators_never_match_the_same_data() {
    let (left, right, data): ([u8; 8], [u8; 8], [u8; 8]) = (kani::any(), kani::any(), kani::any());
    let (left_len, right_len): (usize, usize) = (kani::any(), kani::any());
    kani::assume(left_len <= 8 && right_len <= 8);
    let (left, right) = (&left[..left_len], &right[..right_len]);
    if distinguishable(left, right) {
        assert!(!(data.starts_with(left) && data.starts_with(right)));
    }
}
