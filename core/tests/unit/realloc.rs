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

#[test]
fn a_shrink_refunds_the_removed_rent_and_leaves_other_lamports() {
    assert!(removed_rent(500, 500, 300) == 200);
    assert!(removed_rent(5_000_000, 500, 300) == 200);
}

#[test]
fn a_shrink_never_takes_the_account_below_its_new_minimum() {
    assert!(removed_rent(350, 500, 300) == 50);
    assert!(removed_rent(300, 500, 300) == 0);
    assert!(removed_rent(100, 500, 300) == 0);
}

#[test]
fn a_grow_refunds_nothing() {
    assert!(removed_rent(5_000_000, 300, 500) == 0);
    assert!(removed_rent(500, 500, 500) == 0);
}
