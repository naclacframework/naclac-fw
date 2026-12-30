//! The limits on the accounts of one pinocchio CPI, and the check that a call's accounts fit them.

/// Max accounts accepted by pinocchio CPI helpers; exceeding returns an error. The helper
/// holding an array of this many is never inlined, since the array takes most of a 4 KB
/// stack frame.
pub const MAX_CPI_ACCOUNTS: usize = 64;

/// Whether a CPI may have more than [`MAX_CPI_ACCOUNTS`] accounts, building its lists on the
/// heap: always on `solana`, and with the `cpi-heap` feature on pinocchio.
pub const HEAP_CPI: bool = cfg!(any(not(feature = "pinocchio"), feature = "cpi-heap"));

/// Max accounts of a pinocchio helper that is inlined, whose account array is therefore in its
/// caller's stack frame.
#[cfg(feature = "pinocchio")]
pub(crate) const MAX_INLINE_CPI_ACCOUNTS: usize = 32;

/// The accounts to reserve stack room for, for a call with `declared` accounts and a list of
/// at most `listed` more: all of them, up to [`MAX_CPI_ACCOUNTS`].
pub const fn cpi_account_bound(declared: usize, listed: usize) -> usize {
    let wanted = declared.saturating_add(listed);
    if wanted <= MAX_CPI_ACCOUNTS {
        wanted
    } else {
        MAX_CPI_ACCOUNTS
    }
}

/// [`cpi_account_bound`], never below `declared`: the length of an array the declared
/// accounts are written into.
pub const fn cpi_account_slots(declared: usize, listed: usize) -> usize {
    let bound = cpi_account_bound(declared, listed);
    if bound >= declared {
        bound
    } else {
        declared
    }
}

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
