//! The account-count limits of an instruction, the lookup-array capacity an accounts struct
//! needs, and the error for a count outside its range.

/// Non-duplicate sentinel; values `0..=254` alias an earlier account index.
pub const NON_DUP_MARKER: u8 = u8::MAX;

/// Maximum account entries per instruction, duplicates included.
pub const MAX_ACCOUNT_ENTRIES: usize = 255;
const _: () = assert!(MAX_ACCOUNT_ENTRIES <= NON_DUP_MARKER as usize);

/// Smallest of 64, 128, or `MAX_ACCOUNT_ENTRIES` leaving room for at least one remaining slot.
pub const fn default_lookup_slots(declared: usize) -> usize {
    if declared < 64 {
        64
    } else if declared < 128 {
        128
    } else {
        assert!(
            declared < MAX_ACCOUNT_ENTRIES,
            "Naclac Error: this Accounts struct declares so many accounts that its `Remaining` \
             field has no room. Reduce the declared accounts."
        );
        MAX_ACCOUNT_ENTRIES
    }
}

/// Lookup capacity for `declared` plus `slots`, saturating so oversized values hit the assertion.
pub const fn lookup_slots_with(declared: usize, slots: usize) -> usize {
    declared.saturating_add(slots)
}

/// Largest entry in `slots`, or `0` if empty.
pub const fn max_lookup_slots(slots: &[usize]) -> usize {
    let mut max = 0;
    let mut index = 0;
    while index < slots.len() {
        if slots[index] > max {
            max = slots[index];
        }
        index += 1;
    }
    max
}

/// Error for counts outside `declared..=LOOKUP_SLOTS`.
#[cold]
#[inline(never)]
pub fn account_count_error(num_accounts: usize, declared: usize) -> crate::prelude::ProgramError {
    if num_accounts < declared {
        crate::error::NaclacError::NotEnoughAccountKeys.err(0)
    } else {
        crate::error::NaclacError::TooManyAccountEntries.err(0)
    }
}

#[cfg(test)]
#[path = "../../tests/unit/cursor/slots.rs"]
mod tests;
