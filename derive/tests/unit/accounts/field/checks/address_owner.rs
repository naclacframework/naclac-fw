//! Unit tests for `src/accounts/field/checks/address_owner.rs`.

use {super::owner_checks, crate::accounts::field::parser::parse_struct_fields};

fn owner_code(fields: &str) -> String {
    let item: syn::ItemStruct = syn::parse_str(&format!("struct S {{ {fields} }}")).unwrap();
    let syn::Fields::Named(named) = &item.fields else {
        panic!("a struct with named fields");
    };
    let parsed = parse_struct_fields(named).unwrap();
    owner_checks(&parsed[0], &parsed)
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn an_owner_naming_another_field_is_checked_once_against_its_slot() {
    let code = owner_code("#[account(owner = o)] a: Account<A>, o: Signer");
    assert_eq!(code.matches("ConstraintOwner").count(), 1, "{code}");
    assert!(code.contains("& accounts [1usize]"), "{code}");
}
