//! Unit tests for `src/realloc.rs`.

use super::*;

#[cfg(feature = "pinocchio")]
fn rent_with(lamports_per_byte: u64) -> Rent {
    Rent::from_bytes(&lamports_per_byte.to_le_bytes()).unwrap()
}

#[cfg(not(feature = "pinocchio"))]
fn rent_with(lamports_per_byte: u64) -> Rent {
    Rent {
        lamports_per_byte,
        ..Rent::default()
    }
}

#[test]
fn the_minimum_is_overhead_plus_space_times_the_rate() {
    let rent = rent_with(6960);
    assert!(minimum_balance_under(&rent, 0).unwrap() == 128 * 6960);
    assert!(minimum_balance_under(&rent, 100).unwrap() == 228 * 6960);
}

#[test]
fn the_limits_are_inclusive() {
    let max_space = 10 * 1024 * 1024;
    let max_rate = 1_759_197_129_867;
    assert!(minimum_balance_under(&rent_with(1), max_space).is_ok());
    assert!(minimum_balance_under(&rent_with(1), max_space + 1).is_err());
    assert!(minimum_balance_under(&rent_with(max_rate), max_space).is_ok());
    assert!(minimum_balance_under(&rent_with(max_rate + 1), 0).is_err());
}
