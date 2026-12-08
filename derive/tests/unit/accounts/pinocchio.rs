//! Unit tests for `src/accounts/pinocchio.rs`.

use super::account_count_check;

#[test]
fn one_wrapping_compare_rejects_too_few_and_too_many_accounts() {
    let samples = (0..=130).chain([usize::MAX - 1, usize::MAX]);
    for declared in 0..=64usize {
        for num in samples.clone() {
            let rejected = num.wrapping_sub(declared) > 64 - declared;
            assert_eq!(
                rejected,
                num < declared || num > 64,
                "declared {declared}, num {num}"
            );
        }
    }
}

#[test]
fn up_to_64_declared_accounts_use_the_wrapping_compare() {
    let code = account_count_check(3).to_string();
    assert!(
        code.contains("__num_accounts . wrapping_sub (3usize) > 61usize"),
        "{code}"
    );
}

#[test]
fn more_than_64_declared_accounts_do_not_compile() {
    let code = account_count_check(65).to_string();
    assert!(code.contains("compile_error"), "{code}");
    assert!(code.contains("declares 65 accounts"), "{code}");
}
