//! Kani proofs for `src/cpi/limits.rs`.

use super::*;

/// `cpi_account_bound` and `cpi_account_slots` never panic. The bound is every account up to
/// `MAX_CPI_ACCOUNTS`; the slots also hold every declared account.
#[kani::proof]
fn prove_cpi_account_bound_and_slots_are_within_the_limit() {
    let declared: usize = kani::any();
    let listed: usize = kani::any();

    let bound = cpi_account_bound(declared, listed);
    match declared.checked_add(listed) {
        Some(total) if total <= MAX_CPI_ACCOUNTS => assert!(bound == total),
        _ => assert!(bound == MAX_CPI_ACCOUNTS),
    }
    assert!(cpi_account_slots(declared, listed) == bound.max(declared));
}

/// `cpi_account_count_fits` never panics and matches `fixed.checked_add(extra) <= max`.
#[kani::proof]
fn prove_cpi_account_count_fits_never_panics_and_is_correct() {
    let fixed: usize = kani::any();
    let extra: usize = kani::any();
    let max: usize = kani::any();

    let result = cpi_account_count_fits(fixed, extra, max);
    match fixed.checked_add(extra) {
        Some(total) => assert_eq!(result, total <= max),
        None => assert!(!result, "an overflowing sum must never fit"),
    }
}
