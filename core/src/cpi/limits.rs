//! The limit on the accounts of one pinocchio CPI, and the check that a call's accounts fit it.

/// Max accounts accepted by pinocchio CPI helpers; exceeding returns an error.
pub const MAX_CPI_ACCOUNTS: usize = 32;

/// True if `fixed + extra <= max` without `usize` overflow.
pub const fn cpi_account_count_fits(fixed: usize, extra: usize, max: usize) -> bool {
    match fixed.checked_add(extra) {
        Some(total) => total <= max,
        None => false,
    }
}

#[cfg(kani)]
#[path = "../../kani/cpi/limits.rs"]
mod kani_proofs;
