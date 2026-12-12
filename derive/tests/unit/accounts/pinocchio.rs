//! Unit tests for `src/accounts/pinocchio.rs`.

use super::account_count_check;

#[test]
fn one_wrapping_compare_rejects_too_few_and_too_many_accounts() {
    let samples = (0..=300).chain([usize::MAX - 1, usize::MAX]);
    for max in [64usize, 255] {
        for declared in 0..=max {
            for num in samples.clone() {
                let rejected = num.wrapping_sub(declared) > max.wrapping_sub(declared);
                assert_eq!(
                    rejected,
                    num < declared || num > max,
                    "max {max}, declared {declared}, num {num}"
                );
            }
        }
    }
}

#[test]
fn the_count_check_compares_against_the_shared_limit() {
    let code = account_count_check(3).to_string();
    assert!(
        code.contains("__num_accounts . wrapping_sub (3usize) >"),
        "{code}"
    );
    assert!(
        code.contains("Self :: LOOKUP_SLOTS . wrapping_sub (3usize)"),
        "{code}"
    );
}
