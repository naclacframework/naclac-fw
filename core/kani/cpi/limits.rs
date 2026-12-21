//! Kani proofs for `src/cpi/limits.rs`.

use super::*;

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
