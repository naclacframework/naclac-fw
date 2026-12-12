//! Unit tests for `src/accounts/remaining.rs`.

use super::split;

fn fields_of(source: &str) -> syn::FieldsNamed {
    let item: syn::ItemStruct = syn::parse_str(source).unwrap();
    match item.fields {
        syn::Fields::Named(named) => named,
        _ => panic!("test structs have named fields"),
    }
}

fn error_of(source: &str) -> String {
    match split(&fields_of(source)) {
        Err(error) => error.to_string(),
        Ok(_) => panic!("expected an error"),
    }
}

#[test]
fn a_struct_without_the_field_is_returned_unchanged() {
    let (declared, remaining) = split(&fields_of("struct S { a: Signer, b: Account<X> }")).unwrap();
    assert!(remaining.is_none());
    assert!(declared.named.len() == 2);
}

#[test]
fn the_trailing_field_is_split_off_with_its_item_type() {
    let (declared, remaining) = split(&fields_of(
        "struct S { a: Signer, rest: Remaining<Account<Bet>> }",
    ))
    .unwrap();
    let remaining = remaining.unwrap();
    assert!(declared.named.len() == 1);
    assert!(remaining.ident == "rest");
    assert!(!remaining.mutable && remaining.slots.is_none());
    let item = &remaining.item_ty;
    assert!(quote::quote!(#item).to_string() == "Account < Bet >");
}

#[test]
fn mut_and_slots_are_read_from_the_account_attribute() {
    let (_, remaining) = split(&fields_of(
        "struct S { #[account(mut, slots = 10)] rest: Remaining<Account<Bet>> }",
    ))
    .unwrap();
    let remaining = remaining.unwrap();
    assert!(remaining.mutable);
    let slots = remaining.slots.unwrap();
    assert!(quote::quote!(#slots).to_string() == "10");
}

#[test]
fn a_safety_doc_comment_is_recorded() {
    let (_, remaining) = split(&fields_of(
        "struct S { /// SAFETY: checked by the handler.\n rest: Remaining<UncheckedAccount> }",
    ))
    .unwrap();
    assert!(remaining.unwrap().has_safety_doc);
}

#[test]
fn the_field_must_be_last() {
    let error = error_of("struct S { rest: Remaining<Account<Bet>>, a: Signer }");
    assert!(error.contains("must be the last field"), "{error}");
}

#[test]
fn a_second_field_is_rejected_because_the_first_is_then_not_last() {
    let error = error_of("struct S { one: Remaining<A>, two: Remaining<B> }");
    assert!(error.contains("must be the last field"), "{error}");
}

#[test]
fn every_supported_key_is_read() {
    let (_, remaining) = split(&fields_of(
        "struct S { #[account(mut, signer, executable, rent_exempt, owner = token_program, \
         slots = 3)] rest: Remaining<A> }",
    ))
    .unwrap();
    let remaining = remaining.unwrap();
    assert!(remaining.mutable && remaining.signer && remaining.executable && remaining.rent_exempt);
    let owner = remaining.owner.unwrap();
    assert!(quote::quote!(#owner).to_string() == "token_program");
    assert!(remaining.slots.is_some());
}

#[test]
fn no_key_means_no_check() {
    let (_, remaining) = split(&fields_of("struct S { rest: Remaining<A> }")).unwrap();
    let remaining = remaining.unwrap();
    assert!(!remaining.mutable && !remaining.signer && !remaining.executable);
    assert!(!remaining.rent_exempt && remaining.owner.is_none());
}

#[test]
fn other_account_keys_are_rejected() {
    let error = error_of("struct S { #[account(seeds = [b\"x\"])] rest: Remaining<A> }");
    assert!(error.contains("accepts only `mut`, `signer`"), "{error}");
}
