//! Unit tests for `src/accounts/loadable.rs`.

use {
    super::{declared_count_guard, with_list_slots},
    quote::quote,
};

#[test]
fn a_mut_list_sets_every_slot_from_its_first_to_the_struct_limit() {
    let code = with_list_slots(quote! { [0u64; 4] }, 3).to_string();
    assert!(code.contains("let mut __mask = [0u64 ; 4]"), "{code}");
    assert!(code.contains("let mut __slot = 3usize"), "{code}");
    assert!(
        code.contains("while __slot < Self :: LOOKUP_SLOTS"),
        "{code}"
    );
    assert!(
        code.contains("mut_mask_set_bit (__mask , __slot)"),
        "{code}"
    );
}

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
