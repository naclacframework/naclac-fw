//! Unit tests for `src/accounts/field/checks/address_owner.rs`.

use {
    super::{address_checks, owner_checks},
    crate::accounts::field::parser::{parse_struct_fields, ParsedField},
    proc_macro2::TokenStream,
};

fn code(fields: &str, checks: fn(&ParsedField, &[ParsedField]) -> Vec<TokenStream>) -> String {
    let item: syn::ItemStruct = syn::parse_str(&format!("struct S {{ {fields} }}")).unwrap();
    let syn::Fields::Named(named) = &item.fields else {
        panic!("a struct with named fields");
    };
    let parsed = parse_struct_fields(named).unwrap();
    checks(&parsed[0], &parsed)
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(" ")
}

fn owner_code(fields: &str) -> String {
    code(fields, owner_checks)
}

#[test]
fn a_written_address_on_an_interface_is_compared() {
    let code = code(
        "#[account(address = TOKEN_2022_PROGRAM_ID)] p: Interface<TokenInterface>",
        address_checks,
    );
    assert!(code.contains("ConstraintAddress"), "{code}");
    assert!(code.contains("TOKEN_2022_PROGRAM_ID"), "{code}");
    assert!(!code.contains("CHECKS_PROGRAM_ID"), "{code}");
}

#[test]
fn the_implied_address_of_a_program_field_leaves_the_check_to_its_type() {
    let code = code("p: Program<Token>", address_checks);
    assert!(code.contains("CHECKS_PROGRAM_ID"), "{code}");
    assert!(!code.contains("ConstraintAddress"), "{code}");
}

#[test]
fn an_owner_naming_another_field_is_checked_once_against_its_slot() {
    let code = owner_code("#[account(owner = o)] a: Account<A>, o: Signer");
    assert_eq!(code.matches("ConstraintOwner").count(), 1, "{code}");
    assert!(code.contains("& accounts [1usize]"), "{code}");
}

#[test]
fn a_custom_error_replaces_the_default_in_every_form_of_address_and_owner() {
    for value in ["X", "o"] {
        let attribute = format!("#[account(address = {value} @ MyError::Bad)]");
        let fields = format!("{attribute} a: Signer, o: Signer");
        let code = code(&fields, address_checks);
        assert!(code.contains("Err (MyError :: Bad . into ())"), "{code}");
        assert!(!code.contains("ConstraintAddress"), "{code}");
    }
    for value in ["X", "o", "\"11111111111111111111111111111111\""] {
        let attribute = format!("#[account(owner = {value} @ MyError::Bad)]");
        let code = owner_code(&format!("{attribute} a: Account<A>, o: Signer"));
        assert!(code.contains("Err (MyError :: Bad . into ())"), "{code}");
        assert!(!code.contains("ConstraintOwner"), "{code}");
    }
}

#[test]
fn an_address_with_a_comma_in_its_generics_still_parses() {
    let code = code(
        "#[account(address = Ids::<A, B>::ID @ MyError::Bad, mut)] a: Signer",
        address_checks,
    );
    assert!(code.contains("Ids :: < A , B > :: ID"), "{code}");
    assert!(code.contains("MyError :: Bad"), "{code}");
}
