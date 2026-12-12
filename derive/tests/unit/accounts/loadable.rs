//! Unit tests for `src/accounts/loadable.rs`.

use super::declared_count_guard;

#[test]
fn the_guard_asserts_the_declared_count_against_the_shared_limit() {
    let code = declared_count_guard(65).to_string();
    assert!(
        code.contains("65usize <= naclac_lang :: prelude :: MAX_ACCOUNT_ENTRIES"),
        "{code}"
    );
    assert!(
        code.contains("more accounts than one instruction can carry"),
        "{code}"
    );
}
