//! Kani proofs for `src/realloc.rs`.

use super::*;

/// For every balance and every pair of minimums, the refund is at most the rent of the removed
/// bytes and never takes the account below its new minimum.
#[kani::proof]
fn prove_shrink_refund_takes_only_the_removed_rent() {
    let held: u64 = kani::any();
    let old_minimum: u64 = kani::any();
    let new_minimum: u64 = kani::any();
    kani::assume(new_minimum <= old_minimum);

    let refund = shrink_refund(held, old_minimum, new_minimum);
    assert!(refund <= old_minimum - new_minimum);
    assert!(refund <= held);
    if held >= new_minimum {
        assert!(held - refund >= new_minimum);
    } else {
        assert!(refund == 0);
    }
}
