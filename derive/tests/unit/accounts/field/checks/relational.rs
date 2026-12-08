//! Unit tests for `src/accounts/field/checks/relational.rs`.

use {
    super::generate_relational_checks, crate::accounts::field::parser::parse_struct_fields,
    quote::quote,
};

fn checks(fields: &str) -> String {
    let item: syn::ItemStruct = syn::parse_str(&format!("struct S {{ {fields} }}")).unwrap();
    let syn::Fields::Named(named) = &item.fields else {
        panic!("a struct with named fields");
    };
    let parsed = parse_struct_fields(named).unwrap();
    generate_relational_checks(&parsed, quote! { __me })
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn a_required_relation_reads_the_field_directly() {
    let code = checks("#[account(maker = maker)] a: Account<A>, maker: Signer");
    assert!(code.contains("__me . a . maker"), "{code}");
    assert!(!code.contains("if let Some"), "{code}");
}

#[test]
fn an_optional_relation_runs_only_when_the_account_is_present() {
    let code = checks("#[account(maker = maker)] a: Option<Account<A>>, maker: Signer");
    assert!(
        code.contains("if let Some (__account) = & __me . a"),
        "{code}"
    );
    assert!(code.contains("__account . maker"), "{code}");
}

#[test]
fn an_init_if_needed_relation_is_checked_unless_this_instruction_created_the_account() {
    let code = checks(
        "#[account(init_if_needed, payer = maker, maker = maker)] a: Account<A>, \
         #[account(mut)] maker: Signer",
    );
    assert!(code.contains("if ! __created_a"), "{code}");
    assert!(code.contains("__me . a . maker"), "{code}");
}

#[test]
fn an_init_relation_is_never_checked() {
    let code = checks(
        "#[account(init, payer = maker, maker = maker)] a: Account<A>, \
         #[account(mut)] maker: Signer",
    );
    assert!(code.is_empty(), "{code}");
}

#[test]
fn an_owner_naming_another_field_is_not_checked_again_after_loading() {
    let code = checks("#[account(owner = o)] a: Account<A>, o: Signer");
    assert!(code.is_empty(), "{code}");
}

#[test]
fn a_relation_target_that_is_optional_is_an_error() {
    let code = checks("#[account(maker = maker)] a: Account<A>, maker: Option<Signer>");
    assert!(code.contains("compile_error"), "{code}");
    assert!(code.contains("is optional"), "{code}");
    assert!(!code.contains("__val"), "{code}");
}

#[test]
fn an_owner_target_that_is_optional_is_an_error() {
    let code = checks("#[account(owner = o)] a: Account<A>, o: Option<Signer>");
    assert!(code.contains("compile_error"), "{code}");
    assert!(code.contains("names an optional account"), "{code}");
    assert!(!code.contains("__actual_owner"), "{code}");
}
